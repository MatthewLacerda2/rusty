//! Simpler triangle lists over a sub-mesh's vertices (Unity's *Mesh LOD*), each in the order a GPU
//! draws fastest. Never in `SubMesh::indices`: bakes hash it.

mod cover;
mod deviation;
mod drops;
mod held;
mod lost;
mod pieces;
mod source;
#[cfg(test)]
mod tests;
mod turn;

use std::ops::Range;
use std::sync::Arc;

use super::mesh_data::SubMesh;
use source::Source;

pub const MAX_LEVELS: usize = 7;
pub const MIN_TRIANGLES: usize = 256;
pub const MIN_LEVEL_TRIANGLES: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub struct MeshLod {
    pub indices: Vec<u32>,
    /// One per run of the sub-mesh.
    pub runs: Vec<Range<u32>>,
    /// The farthest the full mesh's vertices, and all of a dropped piece, lie from this surface:
    /// the mesh's own metres, in bind pose. A flat mesh's is 0, whatever its shading.
    pub error: f32,
    /// The most any normal left turns, as the length between the two unit vectors.
    pub turn: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshLods {
    /// Finest first; `error` and `turn` never fall.
    pub levels: Vec<MeshLod>,
}

impl MeshLods {
    pub fn fits(&self, vertices: usize, runs: usize) -> bool {
        let inside = |list: &[u32]| list.iter().all(|&i| (i as usize) < vertices);
        let level = |l: &MeshLod| {
            inside(&l.indices)
                && l.runs.len() == runs
                && super::clusters::covers(&l.runs, l.indices.len() as u32)
                && l.error.is_finite()
                && l.error >= 0.0
                && (0.0..=2.0).contains(&l.turn)
        };
        self.levels.len() <= MAX_LEVELS
            && self.levels.iter().all(level)
            && self
                .levels
                .windows(2)
                .all(|w| w[0].error <= w[1].error && w[0].turn <= w[1].turn)
    }

    pub fn bytes(&self) -> usize {
        let indices = self.levels.iter().map(|l| l.indices.len());
        indices.sum::<usize>() * size_of::<u32>()
    }
}

/// After `clusters::apply`, which reorders the triangles a level is made from.
pub fn apply(sub: &mut SubMesh, generate: bool) {
    let source = (generate && sub.indices.len() / 3 >= MIN_TRIANGLES).then(|| Source::of(sub));
    let levels = source.flatten().map(|s| build(&s)).unwrap_or_default();
    sub.lods = (!levels.is_empty()).then(|| Arc::new(MeshLods { levels }));
}

fn build(source: &Source) -> Vec<MeshLod> {
    let mut levels: Vec<MeshLod> = Vec::new();
    let pieces = pieces::Pieces::of(source);
    let mut drops = drops::Drops::of(source, &pieces);
    let mut finer = source.full();
    let mut last = source.indices.len() / 3;
    for step in 1..=MAX_LEVELS {
        let simpler = |(run, finer): (Range<u32>, &Vec<u32>)| {
            let full = drops.left_of(source.run(run.clone()));
            let out = source.simplified(&full, (run.len() / 3) >> step);
            pieces.keep_solid(&full, finer, out)
        };
        let mut next: Vec<Vec<u32>> = source
            .runs
            .iter()
            .cloned()
            .zip(&finer)
            .map(simpler)
            .collect();
        drops.reach(&mut next, (source.indices.len() / 3) >> step);
        let triangles = next.iter().map(Vec::len).sum::<usize>() / 3;
        if triangles < MIN_LEVEL_TRIANGLES {
            break;
        }
        if triangles * 5 > last * 4 {
            // One piece may be two steps' share.
            if drops.any() {
                finer = next;
                continue;
            }
            break;
        }
        let before = levels.last().map_or((0.0, 0.0), |l| (l.error, l.turn));
        let left = drops.left_of(source.indices);
        let (error, turn) = deviation::of(source, &left, &next.concat(), before);
        let error = drops.error(&next, error);
        if !error.is_finite() {
            break;
        }
        let (indices, runs) = source.ordered(&next);
        levels.push(MeshLod {
            indices,
            runs,
            error,
            turn,
        });
        (finer, last) = (next, triangles);
    }
    levels
}
