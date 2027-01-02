use std::ops::Range;

use crate::draw::batch::IndexRun;
use rusty_asset::mesh_lods::{MeshLod, MeshLods};

/// Of a level's mean edge, the least its error counts as: a flat mesh's levels all say 0, whatever
/// their normals and UVs lose.
const SHADING: f32 = 0.05;

#[derive(Debug, PartialEq)]
pub(crate) struct MeshLevels {
    full: Vec<IndexRun>,
    /// Finest first; `error` never falls.
    coarser: Vec<Level>,
}

#[derive(Debug, PartialEq)]
struct Level {
    /// Metres, before the object's scale.
    error: f32,
    /// Radians, near enough: what the import says its normals turn.
    turn: f32,
    /// One per `full`'s, or empty.
    runs: Vec<IndexRun>,
}

impl MeshLevels {
    /// `first`: where the levels start in the index buffer. `size`: the mesh's box, across.
    pub(crate) fn of(
        lods: &MeshLods,
        full: impl Iterator<Item = Range<u32>>,
        (mut first, size): (u32, f32),
    ) -> Self {
        let level = |lod: &MeshLod| {
            let count = lod.indices.len() as u32;
            let edge = size / (count as f32 / 3.0).sqrt();
            let runs = lod.runs.iter();
            let runs = runs.map(|r| (first + r.start..first + r.end).into());
            let level = Level {
                error: lod.error.max(edge * SHADING),
                turn: lod.turn,
                runs: runs.collect(),
            };
            first += count;
            level
        };
        Self {
            coarser: lods.levels.iter().map(level).collect(),
            full: full.map(IndexRun::from).collect(),
        }
    }

    pub(crate) fn count(&self) -> usize {
        self.coarser.len()
    }

    /// What `level` draws in place of `full`, one run or several joined; itself at level 0.
    pub(crate) fn run(&self, level: usize, full: IndexRun) -> IndexRun {
        let level = level.checked_sub(1).and_then(|at| self.coarser.get(at));
        let joined = level.and_then(|level| {
            let first = self.full.iter().position(|run| run.start == full.start)?;
            let last = self.full.iter().rposition(|run| run.end == full.end)?;
            // A level's runs touch, as the import checks.
            let runs = level.runs.get(first..=last)?;
            Some((runs.first()?.start..runs.last()?.end).into())
        });
        joined.unwrap_or(full)
    }

    pub(super) fn within(
        &self,
        (metres, radians): (f32, f32),
        (scale, gloss): (f32, f32),
    ) -> usize {
        self.coarser
            .partition_point(|l| l.error * scale <= metres && l.turn * gloss * 2.0 <= radians)
    }
}
