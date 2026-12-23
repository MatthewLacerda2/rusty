//! The bake's painted runs as `rt/bake_paint.wgsl` reads them.

use rusty_lighting::lightmap::{BakeScene, Paint};

/// `PAINT_NONE`.
pub(super) const NO_PAINT: u32 = u32::MAX;

/// Each run's place in `words` once its paint is packed there, by mesh, or [`NO_PAINT`].
pub(super) fn pack(scene: &BakeScene, words: &mut Vec<u32>) -> Vec<Vec<u32>> {
    let mut place = |paint: &Paint| {
        let at = words.len() as u32;
        let samples = at + 2 * paint.tris.len() as u32;
        let tris = paint.tris.iter();
        words.extend(tris.flat_map(|&[first, side]| [samples + 2 * first, side]));
        words.extend(paint.samples.iter().flatten());
        at
    };
    let mut runs = Vec::with_capacity(scene.meshes.len());
    for mesh in &scene.meshes {
        let paints = mesh.runs.iter().map(|r| r.paint.as_deref());
        runs.push(paints.map(|p| p.map_or(NO_PAINT, &mut place)).collect());
    }
    runs
}

/// What `pack` adds, without making it.
#[cfg(any(test, feature = "dev"))]
pub(super) fn bytes(scene: &BakeScene) -> u64 {
    let runs = scene.meshes.iter().flat_map(|m| &m.runs);
    let paints = runs.filter_map(|r| r.paint.as_deref());
    let count = |p: &Paint| (p.tris.len() + p.samples.len()) as u64;
    8 * paints.map(count).sum::<u64>()
}
