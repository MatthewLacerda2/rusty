//! Simpler triangle lists over a sub-mesh's vertices (Unity's *Mesh LOD*), and the full list as a
//! GPU draws it fastest. Never in `SubMesh::indices`: bakes hash its order.

mod deviation;
mod pieces;
mod source;
#[cfg(test)]
mod tests;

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
    /// The farthest the full mesh's vertices lie from this surface, in the mesh's own metres, in
    /// bind pose. Shading is not in it: a flat mesh's is 0.
    pub error: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MeshLods {
    /// Each run in its own range; empty where `SubMesh::indices` is already as good.
    pub full: Vec<u32>,
    /// Finest first; `error` never falls.
    pub levels: Vec<MeshLod>,
}

impl MeshLods {
    pub fn fits(&self, indices: usize, vertices: usize, runs: usize) -> bool {
        let inside = |list: &[u32]| list.iter().all(|&i| (i as usize) < vertices);
        let level = |l: &MeshLod| {
            inside(&l.indices)
                && l.runs.len() == runs
                && super::clusters::covers(&l.runs, l.indices.len() as u32)
                && l.error.is_finite()
                && l.error >= 0.0
        };
        (self.full.is_empty() || self.full.len() == indices)
            && inside(&self.full)
            && self.levels.len() <= MAX_LEVELS
            && self.levels.iter().all(level)
            && self.levels.windows(2).all(|w| w[0].error <= w[1].error)
    }

    pub fn bytes(&self) -> usize {
        let levels = self.levels.iter().map(|l| l.indices.len()).sum::<usize>();
        (self.full.len() + levels) * size_of::<u32>()
    }
}

/// After `clusters::apply`, whose order the GPU keeps.
pub fn apply(sub: &mut SubMesh, levels: bool) {
    sub.lods = Source::of(sub).and_then(|source| {
        let full = match sub.clusters {
            Some(_) => Vec::new(),
            None => source.ordered(&source.full()).0,
        };
        let full = if sub.indices == full {
            Vec::new()
        } else {
            full
        };
        let levels = if levels { build(&source) } else { Vec::new() };
        let lods = MeshLods { full, levels };
        (lods != MeshLods::default()).then(|| Arc::new(lods))
    });
}

fn build(source: &Source) -> Vec<MeshLod> {
    let mut levels: Vec<MeshLod> = Vec::new();
    let total = source.indices.len() / 3;
    if total < MIN_TRIANGLES {
        return levels;
    }
    let pieces = pieces::Pieces::of(source);
    let mut finer = source.full();
    let mut last = total;
    for step in 1..=MAX_LEVELS {
        let simpler = |(run, finer): (Range<u32>, &Vec<u32>)| {
            let full = source.run(run);
            let out = source.simplified(full, (full.len() / 3) >> step);
            pieces.keep_solid(full, finer, out)
        };
        let next: Vec<Vec<u32>> = source
            .runs
            .iter()
            .cloned()
            .zip(&finer)
            .map(simpler)
            .collect();
        let triangles = next.iter().map(Vec::len).sum::<usize>() / 3;
        if triangles < MIN_LEVEL_TRIANGLES || triangles * 5 > last * 4 {
            break;
        }
        let strayed = deviation::of(source, &next.concat());
        let before = levels.last().map_or(0.0, |l| l.error);
        let (indices, runs) = source.ordered(&next);
        levels.push(MeshLod {
            indices,
            runs,
            error: strayed.max(before),
        });
        (finer, last) = (next, triangles);
    }
    levels
}
