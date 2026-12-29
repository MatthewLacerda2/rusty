//! The textures that stream, kept until an upload, a use of one or its sight moves.

use crate::gpu::ops::{remade, KeptList};
use std::collections::{BTreeMap, BTreeSet};

use super::plan::Candidate;
use super::repeat::Repeat;
use super::Mips;
use crate::render_texture::is_render_texture;
use crate::scene::residency::scene_maps;
use crate::{GpuTexture, Renderer};
use rusty_asset::MapRef;
use rusty_components::{
    GrassRendererComponent, ImageComponent, LineComponent, ParticleEmitterComponent,
    SelectableComponent, TrailComponent,
};
use rusty_ecs::{Cursor, World};
use rusty_scene::revision::Revision;
use rusty_scene::Scene;

#[derive(Default)]
pub(super) struct List {
    /// Listed from; `None`: list again.
    pub(super) uploads: Option<Revision>,
    others: Others,
    pub(super) maps: Vec<MapRef>,
    pub(super) candidates: Vec<Candidate>,
    /// Streamed down, and streaming no more.
    pub(super) restores: Vec<MapRef>,
    pub(super) asked: Option<Asked>,
    #[cfg(test)]
    pub(super) work: Work,
}

/// What moves a level besides the candidates themselves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Asked {
    pub active: bool,
    pub budget: u64,
    pub bytes: u64,
    /// [`super::reads::Reads::moves`]: a read taken makes room for one turned away.
    reads: u64,
}

/// Lists made, frames that looked at the levels, plans made.
#[cfg(test)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Work {
    pub lists: u32,
    pub looks: u32,
    pub plans: u32,
}

/// The maps something besides a material binds, which never stream.
#[derive(Default)]
struct Others {
    maps: BTreeSet<MapRef>,
    from: Option<OthersFrom>,
}

struct OthersFrom {
    world: Uses,
    materials: Revision,
    skies: [String; 2],
    fallbacks: Revision,
}

struct Uses {
    images: Cursor<ImageComponent>,
    selectables: Cursor<SelectableComponent>,
    emitters: Cursor<ParticleEmitterComponent>,
    grass: Cursor<GrassRendererComponent>,
    trails: Cursor<TrailComponent>,
    lines: Cursor<LineComponent>,
}

impl Uses {
    fn of(w: &World) -> Self {
        Self {
            images: w.change_cursor(),
            selectables: w.change_cursor(),
            emitters: w.change_cursor(),
            grass: w.change_cursor(),
            trails: w.change_cursor(),
            lines: w.change_cursor(),
        }
    }

    fn quiet(&self, w: &World) -> bool {
        w.quiet(&self.images)
            && w.quiet(&self.selectables)
            && w.quiet(&self.emitters)
            && w.quiet(&self.grass)
            && w.quiet(&self.trails)
            && w.quiet(&self.lines)
    }
}

impl OthersFrom {
    fn holds(&self, scene: &Scene, r: &Renderer) -> bool {
        self.world.quiet(&scene.world)
            && self.materials == scene.materials.revision()
            && self.skies[0] == scene.skybox_path
            && self.skies[1] == r.skybox_path
            && self.fallbacks == r.texture_fallbacks.revision()
    }
}

impl Others {
    /// Whether they changed: a live emitter writes itself every tick, and its maps stay.
    fn refresh(&mut self, scene: &Scene, r: &Renderer) -> bool {
        if self.from.as_ref().is_some_and(|f| f.holds(scene, r)) {
            return false;
        }
        remade(KeptList::UnstreamedMaps);
        let mut now: BTreeSet<MapRef> = scene_maps(scene).collect();
        now.insert(MapRef::from(r.skybox_path.as_str()));
        now.extend(r.texture_fallbacks.keys().cloned());
        self.from = Some(OthersFrom {
            world: Uses::of(&scene.world),
            materials: scene.materials.revision(),
            skies: [scene.skybox_path.clone(), r.skybox_path.clone()],
            fallbacks: r.texture_fallbacks.revision(),
        });
        let moved = now != self.maps;
        self.maps = now;
        moved
    }
}

impl Renderer {
    /// Notes the frame's sights, `height` pixels tall; whether one may have moved.
    pub(super) fn note_sights(&mut self, height: f32) -> bool {
        let of = Some((height, self.materials.revision()));
        let s = &mut self.streaming;
        let same = s.seen == s.noted.0 && s.noted.1 == of;
        std::mem::swap(&mut s.seen, &mut s.noted.0);
        s.seen.clear();
        s.noted.1 = of;
        if same {
            return s.sights.repeat();
        }
        remade(KeptList::TextureSights);
        let drawn = self.seen_pixels(&self.streaming.noted.0, height);
        self.streaming.sights.note(drawn);
        true
    }

    /// Whether anything that moves a level changed.
    pub(super) fn refresh_list(
        &mut self,
        list: &mut List,
        scene: &Scene,
        (sighted, budget_mb): (bool, u32),
    ) -> bool {
        let uploads = Some(self.gpu_textures.revision());
        let listed = list.others.refresh(scene, self) || list.uploads != uploads;
        if listed {
            list.uploads = uploads;
            self.list_streamed(list);
        }
        let asked = Asked {
            active: self.streams_textures(),
            budget: u64::from(budget_mb) << 20,
            bytes: self.texture_bytes(),
            reads: self.streaming.reads.as_ref().map_or(0, |r| r.moves),
        };
        let last = list.asked.replace(asked);
        let reread = last.is_none_or(|l| l.reads != asked.reads);
        let wants = (listed || sighted || reread) && self.refresh_wants(list);
        let look = listed || wants || last != Some(asked);
        #[cfg(test)]
        {
            list.work.lists += u32::from(listed);
            list.work.looks += u32::from(look);
        }
        look
    }

    fn seen_pixels(&self, seen: &[Repeat], height: f32) -> BTreeMap<String, f32> {
        let mut pixels: BTreeMap<String, f32> = BTreeMap::new();
        let worn = seen.iter().enumerate();
        for (group, repeat) in worn.filter(|(_, r)| **r != Repeat::default()) {
            let Some(paths) = self.materials.paths_of(group) else {
                continue;
            };
            for (slot, map) in paths.iter().enumerate() {
                let Some(map) = map else { continue };
                let mips = self.gpu_textures.get(map).and_then(|t| t.mips);
                let size = mips.map_or((1, 1), |m| m.full_size);
                let at = pixels.entry(map.as_str().to_owned()).or_default();
                *at = at.max(repeat.of_slot(slot, size) * height);
            }
        }
        pixels
    }

    fn list_streamed(&self, list: &mut List) {
        remade(KeptList::StreamedTextures);
        let mut both = Vec::new();
        list.restores.clear();
        for (map, tex) in self.gpu_textures.iter() {
            let Some(mips) = tex.mips else {
                continue;
            };
            match list.others.maps.contains(map) || is_render_texture(map.as_str()) {
                false => both.push((map.clone(), candidate(tex, mips))),
                true if mips.dropped > 0 && !self.gave_up_on(map, tex) => {
                    list.restores.push(map.clone())
                }
                true => {}
            }
        }
        both.sort_by(|a, b| a.0.cmp(&b.0));
        list.restores.sort();
        (list.maps, list.candidates) = both.into_iter().unzip();
    }

    fn refresh_wants(&self, list: &mut List) -> bool {
        let mut moved = false;
        let reads = self.streaming.reads.as_ref();
        for (map, c) in list.maps.iter().zip(&mut list.candidates) {
            let tex = &self.gpu_textures[map];
            let sight = self.streaming.sights.of(map.as_str());
            let pixels = sight.map(|(pixels, _)| pixels);
            let coming = reads.and_then(|r| r.coming(map, tex));
            let grows = sight.is_some_and(|(_, drawn)| drawn) && !self.gave_up_on(map, tex);
            let bits = |p: Option<f32>| p.map(f32::to_bits);
            moved |= (bits(c.pixels), c.coming, c.grows) != (bits(pixels), coming, grows);
            (c.pixels, c.coming, c.grows) = (pixels, coming, grows);
        }
        moved
    }
}

#[cfg(test)]
impl super::MipStreaming {
    pub(crate) fn needs(&self) -> Vec<Option<f32>> {
        self.list.candidates.iter().map(|c| c.pixels).collect()
    }
}

fn candidate(tex: &GpuTexture, mips: Mips) -> Candidate {
    let (w, h) = mips.full_size;
    Candidate {
        side: w.max(h),
        dropped: mips.dropped,
        coming: None,
        most: mips.most,
        pixels: None,
        grows: false,
        levels: mips.level_bytes(tex.texture.format()),
    }
}
