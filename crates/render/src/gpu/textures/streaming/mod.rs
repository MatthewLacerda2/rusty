//! Unity's mip streaming: textures keep their levels until the budget is short.

mod plan;
mod reads;
mod shrink;
mod sight;

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use super::compressed::level_bytes;
use super::TextureKind;
use crate::render_texture::is_render_texture;
use crate::scene::residency::scene_maps;
use crate::{GpuTexture, Renderer};
use plan::Candidate;
pub use reads::StreamCounts;
use rusty_asset::MapRef;
use rusty_scene::Scene;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mips {
    pub full_size: (u32, u32),
    pub full: u32,
    pub dropped: u32,
    pub most: u32,
    pub kind: TextureKind,
}

impl Mips {
    pub(crate) fn of(texture: &wgpu::Texture, kind: TextureKind) -> Option<Self> {
        let (size, full) = (texture.size(), texture.mip_level_count());
        let most = match texture.format().block_dimensions() {
            (1, 1) => full - 1,
            _ => rusty_asset::texture_import::max_skip(size.width, size.height, full),
        };
        (most > 0).then_some(Self {
            full_size: (size.width, size.height),
            full,
            dropped: 0,
            most,
            kind,
        })
    }

    /// Each level's bytes in the file's chain, mip 0 first.
    pub(crate) fn level_bytes(&self, format: wgpu::TextureFormat) -> Vec<u64> {
        let size = super::extent(self.full_size.0, self.full_size.1);
        let at = |mip| size.mip_level_size(mip, wgpu::TextureDimension::D2);
        (0..self.full)
            .map(|mip| level_bytes(format, at(mip)))
            .collect()
    }

    fn dropping(self, by: u32) -> Self {
        Self {
            dropped: self.dropped + by,
            ..self
        }
    }
}

pub(crate) struct MipStreaming {
    /// Headless only when asked: a golden never depends on read timing.
    pub(crate) allowed: bool,
    /// Per material group: the largest share of the view's height it covered.
    seen: Vec<f32>,
    sights: sight::Sights,
    reads: Option<reads::Reads>,
    shrinks: u64,
    /// Uploads a read was turned down for.
    given_up: BTreeMap<MapRef, reads::Asked>,
    warned: bool,
}

impl MipStreaming {
    pub(crate) fn new(allowed: bool) -> Self {
        Self {
            allowed,
            seen: Vec::new(),
            sights: sight::Sights::default(),
            reads: None,
            shrinks: 0,
            given_up: BTreeMap::new(),
            warned: false,
        }
    }

    pub(crate) fn see(&mut self, group: usize, share: f32) {
        if self.seen.len() <= group {
            self.seen.resize(group + 1, 0.0);
        }
        self.seen[group] = self.seen[group].max(share);
    }

    #[cfg(test)]
    pub(crate) fn pending(&self) -> usize {
        self.reads.as_ref().map_or(0, |r| r.in_flight)
    }
}

impl Renderer {
    pub fn stream_textures(&mut self, allowed: bool) {
        self.streaming.allowed = allowed;
    }

    pub fn stream_counts(&self) -> StreamCounts {
        let reads = self.streaming.reads.as_ref();
        StreamCounts {
            shrinks: self.streaming.shrinks,
            in_flight: reads.map_or(0, |r| r.in_flight as u64),
            ..reads.map(|r| r.counts).unwrap_or_default()
        }
    }

    pub(crate) fn streams_textures(&self) -> bool {
        self.streaming.allowed && self.quality.texture_streaming.active
    }

    pub(crate) fn stream_mips(&mut self, scene: &Scene, height: u32, mip_bias: f32) {
        if self.is_aside() {
            return;
        }
        let seen = std::mem::take(&mut self.streaming.seen);
        let active = self.streams_textures();
        let mut copies = shrink::Copies::default();
        self.install_reads(&mut copies);
        self.streaming
            .given_up
            .retain(|_, of| of.strong_count() > 0);
        let drawn = self.seen_pixels(&seen, height as f32 * (-mip_bias).exp2());
        self.streaming.sights.note(drawn);
        let (maps, candidates, restores) = self.candidates(scene);
        let plan = match active && !candidates.is_empty() {
            true => {
                let streamed: u64 = candidates.iter().map(|c| c.bytes(c.dropped)).sum();
                let all: u64 = self
                    .resident_textures()
                    .map(super::compressed::gpu_bytes)
                    .sum();
                let budget = u64::from(self.quality.texture_streaming.budget_mb) << 20;
                plan::plan(&candidates, all - streamed, budget)
            }
            false => plan::Plan {
                targets: vec![0; candidates.len()],
                over: false,
            },
        };
        self.warn_over(plan.over);
        // Restores first: nothing else upgrades them.
        let mut upgrades: Vec<_> = (restores.iter())
            .map(|m| (Some(f32::INFINITY), m, 0))
            .collect();
        for ((map, candidate), target) in maps.iter().zip(&candidates).zip(plan.targets) {
            match target.cmp(&candidate.dropped) {
                Ordering::Greater => self.drop_levels(&mut copies, map, target - candidate.dropped),
                Ordering::Less => upgrades.push((candidate.pixels, map, target)),
                Ordering::Equal => {}
            }
        }
        copies.send(&self.queue);
        upgrades.sort_by(|a, b| b.0.unwrap_or(0.0).total_cmp(&a.0.unwrap_or(0.0)));
        for (_, map, target) in upgrades {
            self.ask_read(map, target);
        }
    }

    fn warn_over(&mut self, over: bool) {
        if over && !std::mem::replace(&mut self.streaming.warned, true) {
            log::warn!(
                "[Render] the textures pass the quality preset's streaming budget ({} MB) with \
                 every streamed one at its smallest: raise texture_streaming.budget_mb",
                self.quality.texture_streaming.budget_mb
            );
        }
    }

    fn seen_pixels(&self, seen: &[f32], height: f32) -> BTreeMap<String, f32> {
        let mut pixels: BTreeMap<String, f32> = BTreeMap::new();
        let worn = seen.iter().enumerate().filter(|(_, &s)| s > 0.0);
        for (group, &share) in worn {
            let Some(paths) = self.materials.paths_of(group) else {
                continue;
            };
            for map in paths.iter().flatten() {
                let at = pixels.entry(map.as_str().to_owned()).or_default();
                *at = at.max(share * height);
            }
        }
        pixels
    }

    /// A material's, never one a UI image, particle, the sky or a second upload binds; and
    /// the ones streamed down that no longer stream, to restore.
    fn candidates(&self, scene: &Scene) -> (Vec<MapRef>, Vec<Candidate>, Vec<MapRef>) {
        let mut others: BTreeSet<MapRef> = scene_maps(scene).collect();
        others.insert(MapRef::from(self.skybox_path.as_str()));
        others.extend(self.texture_fallbacks.keys().cloned());
        let mut both = Vec::new();
        let mut restores = Vec::new();
        for (map, tex) in &self.gpu_textures {
            let Some(mips) = tex.mips else {
                continue;
            };
            match others.contains(map) || is_render_texture(map.as_str()) {
                false => both.push((map.clone(), self.candidate(map, tex, mips))),
                true if mips.dropped > 0 && !self.gave_up_on(map, tex) => {
                    restores.push(map.clone())
                }
                true => {}
            }
        }
        both.sort_by(|a, b| a.0.cmp(&b.0));
        restores.sort();
        let (maps, candidates) = both.into_iter().unzip();
        (maps, candidates, restores)
    }

    fn candidate(&self, map: &MapRef, tex: &Rc<GpuTexture>, mips: Mips) -> Candidate {
        let (w, h) = mips.full_size;
        let sight = self.streaming.sights.of(map.as_str());
        let reads = self.streaming.reads.as_ref();
        Candidate {
            side: w.max(h),
            dropped: mips.dropped,
            coming: reads.and_then(|r| r.coming(map, tex)),
            most: mips.most,
            pixels: sight.map(|(pixels, _)| pixels),
            grows: sight.is_some_and(|(_, drawn)| drawn) && !self.gave_up_on(map, tex),
            levels: mips.level_bytes(tex.texture.format()),
        }
    }

    fn drop_levels(&mut self, copies: &mut shrink::Copies, map: &MapRef, by: u32) {
        let Some(tex) = self.gpu_textures.get(map) else {
            return;
        };
        let gave_up = self.gave_up_on(map, tex);
        let made = self.shrunk(copies, tex, by);
        self.streaming.shrinks += 1;
        self.replace_texture(map, made);
        if let Some(now) = gave_up.then(|| self.gpu_textures.get(map)).flatten() {
            let of = Rc::downgrade(now);
            self.streaming.given_up.insert(map.clone(), of);
        }
    }

    pub(super) fn gave_up_on(&self, map: &MapRef, tex: &Rc<GpuTexture>) -> bool {
        let given_up = self.streaming.given_up.get(map);
        given_up.is_some_and(|of| of.ptr_eq(&Rc::downgrade(tex)))
    }

    pub(super) fn replace_texture(&mut self, map: &MapRef, made: GpuTexture) {
        let variance = made.normal_variance.is_some();
        self.gpu_textures.insert(map.clone(), Rc::new(made));
        // The sky wraps the old upload: re-make it.
        if self.skybox_path == map.as_str() {
            self.skybox_path.clear();
        }
        for (group, paths, owner) in self.materials.binding(map.as_str()) {
            let maps = self.group_maps(&paths);
            let bound = self.material_bind_group(&maps, owner.as_ref());
            self.materials.replace(group, bound);
        }
        if variance {
            self.rewrite_records_wearing(map.as_str());
        }
    }
}

#[cfg(test)]
mod plan_tests;

#[cfg(test)]
pub(super) mod gpu_tests;

#[cfg(test)]
mod budget_gpu_tests;

#[cfg(test)]
mod churn_gpu_tests;

#[cfg(test)]
mod sight_tests;

#[cfg(test)]
mod compressed_gpu_tests;

#[cfg(test)]
mod reads_tests;

#[cfg(test)]
mod audit_gpu_tests;

#[cfg(test)]
mod restore_gpu_tests;

#[cfg(test)]
mod upscale_gpu_tests;
