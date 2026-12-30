//! Unity's mip streaming: textures keep their levels until the budget is short.

mod list;
mod near;
mod plan;
mod reads;
mod repeat;
mod shrink;
mod sight;
mod wanted;

use crate::gpu::ops::{remade, KeptList};
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::rc::Rc;

use super::compressed::level_bytes;
use super::TextureKind;
use crate::{GpuTexture, Renderer};
pub(crate) use near::{NearView, Worn};
pub use reads::StreamCounts;
use rusty_asset::MapRef;
use rusty_scene::revision::Revision;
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
    /// Per material group.
    seen: Vec<repeat::Repeat>,
    /// The last frame's `seen`, with the view's height and the groups' maps it stood for.
    noted: (Vec<repeat::Repeat>, Option<(f32, Revision)>),
    sights: sight::Sights,
    list: list::List,
    /// The uploads' and the fallbacks' bytes, at those revisions.
    pub(crate) map_bytes: Option<((Revision, Revision), u64)>,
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
            noted: Default::default(),
            sights: sight::Sights::default(),
            list: Default::default(),
            map_bytes: None,
            reads: None,
            shrinks: 0,
            given_up: BTreeMap::new(),
            warned: false,
        }
    }

    fn see(&mut self, group: usize, repeat: repeat::Repeat) {
        if self.seen.len() <= group {
            self.seen.resize(group + 1, repeat::Repeat::default());
        }
        self.seen[group].widen(repeat);
    }

    #[cfg(test)]
    pub(crate) fn pending(&self) -> usize {
        self.reads.as_ref().map_or(0, |r| r.in_flight)
    }

    #[cfg(test)]
    pub(crate) fn work(&self) -> list::Work {
        self.list.work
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

    pub(crate) fn stream_mips(
        &mut self,
        scene: &Scene,
        height: u32,
        (mip_bias, budget_mb): (f32, u32),
    ) {
        if self.is_aside() {
            return;
        }
        let mut copies = shrink::Copies::default();
        self.install_reads(&mut copies);
        self.streaming
            .given_up
            .retain(|_, of| of.strong_count() > 0);
        let sighted = self.note_sights(height as f32 * (-mip_bias).exp2());
        let mut list = std::mem::take(&mut self.streaming.list);
        if self.refresh_list(&mut list, scene, (sighted, budget_mb)) {
            self.move_levels(&mut copies, &mut list);
        }
        self.streaming.list = list;
        copies.send(&self.queue);
    }

    fn move_levels(&mut self, copies: &mut shrink::Copies, list: &mut list::List) {
        let asked = list.asked.expect("refreshed");
        let candidates = &list.candidates;
        let streamed: u64 = candidates.iter().map(|c| c.bytes(c.dropped)).sum();
        let others = asked.bytes - streamed;
        let still = match asked.active {
            true => candidates.is_empty() || plan::keeps_all(candidates, others, asked.budget),
            false => candidates.iter().all(|c| c.dropped == 0),
        };
        if still && list.restores.is_empty() {
            return;
        }
        #[cfg(test)]
        {
            list.work.plans += 1;
        }
        remade(KeptList::MipPlan);
        let plan = match asked.active && !candidates.is_empty() {
            true => plan::plan(candidates, others, asked.budget),
            false => plan::Plan {
                targets: vec![0; candidates.len()],
                over: false,
            },
        };
        self.warn_over(plan.over, asked.budget);
        // Restores first: nothing else upgrades them.
        let mut upgrades: Vec<_> = (list.restores.iter())
            .map(|m| (Some(f32::INFINITY), m, 0))
            .collect();
        for ((map, candidate), target) in list.maps.iter().zip(candidates).zip(plan.targets) {
            match target.cmp(&candidate.dropped) {
                Ordering::Greater => self.drop_levels(copies, map, target - candidate.dropped),
                Ordering::Less => upgrades.push((candidate.pixels, map, target)),
                Ordering::Equal => {}
            }
        }
        upgrades.sort_by(|a, b| b.0.unwrap_or(0.0).total_cmp(&a.0.unwrap_or(0.0)));
        for (_, map, target) in upgrades {
            self.ask_read(map, target);
        }
    }

    fn warn_over(&mut self, over: bool, budget: u64) {
        if over && !std::mem::replace(&mut self.streaming.warned, true) {
            log::warn!(
                "[Render] the textures pass the streaming budget ({} MB) with every streamed one \
                 at its smallest: raise texture_streaming.budget_mb or the player's choice \
                 (Graphics.SetTextureBudget)",
                budget >> 20
            );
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
mod keeps_tests;

#[cfg(test)]
mod walk_gpu_tests;

#[cfg(test)]
pub(super) mod gpu_tests;

#[cfg(test)]
mod budget_gpu_tests;

#[cfg(test)]
mod choice_gpu_tests;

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

#[cfg(test)]
mod tiled_gpu_tests;
