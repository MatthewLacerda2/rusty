//! The bake's Cutout runs as `rt/bake_cut.wgsl` reads them.

use std::sync::Arc;

use rusty_asset::sidecar::WrapMode;
use rusty_core::collections::Map;
use rusty_lighting::lightmap::{AlphaMap, BakeMesh, BakeScene, CutTri, Cutout, Skin};

/// `CUT_NONE`: a run without holes.
pub(super) const NO_CUT: u32 = u32::MAX;

pub(super) struct Cuts {
    pub words: Vec<u32>,
    /// Per mesh and run, its header's place in `words`, or [`NO_CUT`].
    pub runs: Vec<Vec<u32>>,
}

/// `WRAP_*`.
fn wrap_word(wrap: WrapMode) -> u32 {
    match wrap {
        WrapMode::Repeat => 0,
        WrapMode::Clamp => 1,
        WrapMode::Mirror => 2,
    }
}

/// Each run with holes, its place among its mesh's and its triangles' first indices.
fn cut_runs(mesh: &BakeMesh) -> impl Iterator<Item = (usize, &Cutout, std::ops::Range<u32>)> {
    let end = mesh.indices.len() as u32;
    let starts = std::iter::once(0).chain(mesh.runs.iter().map(|r| r.end));
    (starts.zip(&mesh.runs).enumerate()).filter_map(move |(r, (start, run))| match &run.skin {
        Skin::Cut(cut) if run.occludes => Some((r, cut, start..run.end.min(end))),
        _ => None,
    })
}

impl Cuts {
    pub fn of(scene: &BakeScene) -> Self {
        let mut words = Vec::new();
        let mut maps = Map::<*const AlphaMap, u32>::default();
        let mut runs = Vec::with_capacity(scene.meshes.len());
        for mesh in &scene.meshes {
            let mut of_mesh = vec![NO_CUT; mesh.runs.len()];
            for (r, cut, range) in cut_runs(mesh) {
                let texels = cut.map.as_ref().map_or(0, |map| {
                    *maps
                        .entry(Arc::as_ptr(map))
                        .or_insert_with(|| push_texels(&mut words, map))
                });
                of_mesh[r] = words.len() as u32;
                let [w, h, wrap] =
                    (cut.map.as_ref()).map_or([0; 3], |m| [m.width, m.height, wrap_word(m.wrap)]);
                words.extend([w, h, wrap, texels]);
                let corners = range.step_by(3).filter_map(|first| CutTri::of(mesh, first));
                let floats = corners.flat_map(|t| t.corners).flat_map(|c| c.to_array());
                words.extend(floats.map(f32::to_bits));
            }
            runs.push(of_mesh);
        }
        Self { words, runs }
    }

    /// `of(scene)`'s bytes, without making it.
    #[cfg(any(test, feature = "dev"))]
    pub fn bytes(scene: &BakeScene) -> u64 {
        let mut maps = Map::<*const AlphaMap, u64>::default();
        let mut words = 0;
        for (_, cut, range) in scene.meshes.iter().flat_map(cut_runs) {
            words += 4 + 9 * range.step_by(3).len() as u64;
            if let Some(map) = &cut.map {
                maps.insert(Arc::as_ptr(map), map.texels.len().div_ceil(4) as u64);
            }
        }
        4 * (words + maps.values().sum::<u64>())
    }
}

/// Four a word, the first lowest.
fn push_texels(words: &mut Vec<u32>, map: &AlphaMap) -> u32 {
    let at = words.len() as u32;
    words.extend(map.texels.chunks(4).map(|four| {
        let mut bytes = [0; 4];
        bytes[..four.len()].copy_from_slice(four);
        u32::from_le_bytes(bytes)
    }));
    at
}
