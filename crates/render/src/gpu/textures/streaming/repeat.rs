//! How large one repeat of a material's textures shows, from its tiling and what wears it.

use super::Worn;
use crate::draw::batch::BatchKey;
use crate::draw::map_slots::Map;
use crate::gpu::pipelines::surface::STANDARD;
use crate::gpu::textures::sampler::TRILINEAR_ANISOTROPY;
use crate::gpu::uniforms::MappingUniform;
use crate::{MaterialData, Renderer};
use rusty_components::UvMapping;

/// The least weight at which a triplanar projection changes the picture.
const FAINT: f32 = 1.0 / 64.0;

/// The most one repeat covers of the view's height.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Repeat {
    maps: [f32; 2],
    detail: [f32; 2],
}

fn larger(a: [f32; 2], b: [f32; 2]) -> [f32; 2] {
    [a[0].max(b[0]), a[1].max(b[1])]
}

/// How much a slope stretches a projected repeat, up to where anisotropic filtering gives up.
fn slope(m: &MappingUniform) -> f32 {
    let most = f32::from(TRILINEAR_ANISOTROPY);
    match m.uv_mapping == UvMapping::Triplanar as u32 {
        true => {
            let least = FAINT.powf(m.blend_sharpness.recip());
            ((2.0 + least * least).sqrt() / least).min(most)
        }
        false => most,
    }
}

impl Repeat {
    pub(super) fn of(m: &MaterialData, worn: &Worn, standard: bool) -> Self {
        let tiled = |st: [f32; 4], of: [f32; 2]| [of[0] / st[0].abs(), of[1] / st[1].abs()];
        let from_uv0 = m.mapping.uv_mapping == UvMapping::Uv0 as u32;
        let projected = |scale: f32| [worn.metre * slope(&m.mapping) / scale; 2];
        let mut maps = match from_uv0 {
            true => tiled(m.mapping.uv_st, worn.uv),
            false => tiled(m.mapping.uv_st, projected(m.mapping.world_scale)),
        };
        // A game's shader may stretch a map over the whole object.
        if !standard {
            maps = larger(maps, [worn.whole; 2]);
        }
        let detail = match (m.detail.use_detail_map != 0, from_uv0) {
            (false, _) => [0.0; 2],
            (true, true) => tiled(m.detail.detail_st, maps),
            (true, false) => tiled(m.detail.detail_st, projected(m.detail.detail_world_scale)),
        };
        Self { maps, detail }
    }

    pub(super) fn widen(&mut self, by: Self) {
        self.maps = larger(self.maps, by.maps);
        self.detail = larger(self.detail, by.detail);
    }

    /// What the texture spreads its longer side over. A right angle's sides, as UVs askew on the
    /// surface reach farther along a diagonal.
    pub(super) fn of_slot(&self, slot: usize, (w, h): (u32, u32)) -> f32 {
        let [u, v] = match slot == Map::Detail as usize {
            true => self.detail,
            false => self.maps,
        };
        let side = w.max(h) as f32;
        (u * side / w as f32).hypot(v * side / h as f32)
    }
}

impl Renderer {
    /// Reads the tiling each frame: a script may move it.
    pub(crate) fn see(&mut self, key: &BatchKey, worn: &Worn) {
        let record = self.retained.records.table().get(key.record);
        let repeat = Repeat::of(record, worn, key.pipeline == STANDARD);
        self.streaming.see(key.material, repeat);
    }
}

#[cfg(test)]
#[path = "repeat_tests.rs"]
mod tests;
