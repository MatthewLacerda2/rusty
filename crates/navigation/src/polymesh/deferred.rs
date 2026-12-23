//! A rebake marks the cells whose eroded spans may differ; `build_deferred_polygons` rebuilds the
//! tiles over them, at once in Play, when the edit settles in the editor.

use std::collections::{BTreeSet, VecDeque};

use crate::bake::{Ahead, CellRect};
use crate::{NavigationGraph, TileKey};
use rusty_scene::Scene;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rebuilt {
    pub tiles: usize,
    pub cells_rasterised: usize,
}

#[derive(Default)]
pub(crate) struct PolygonBuilds {
    pending: Vec<CellRect>,
    /// A streamed piece's, those `ahead` too.
    pub waiting: BTreeSet<TileKey>,
    /// In landing order.
    pub ahead: VecDeque<Ahead>,
    pub syncs: u64,
    /// This tick, whose diff is its share.
    pub marked: bool,
    pub revision: u64,
    /// The cells of the tiles the latest deferred build made.
    last: Vec<CellRect>,
    pub rebuilt: Rebuilt,
}

impl PolygonBuilds {
    pub fn defer(&mut self, changed: &[CellRect]) {
        self.pending.extend_from_slice(changed);
    }

    /// Those waiting.
    pub fn supersede(&mut self, keys: &BTreeSet<TileKey>) -> BTreeSet<TileKey> {
        self.ahead.retain(|a| !keys.contains(&a.key));
        let taken = self.waiting.intersection(keys).copied().collect();
        self.waiting.retain(|k| !keys.contains(k));
        taken
    }

    /// The change's own rebuild takes them: one that repeats would starve them.
    fn read_by_links(&self, changed: &[CellRect]) -> Vec<CellRect> {
        let stale = self.ahead.iter().filter(|a| a.links_read(changed));
        stale.map(Ahead::rect).collect()
    }

    pub fn built(&mut self, cells: Vec<CellRect>) {
        self.revision = self.revision.wrapping_add(1);
        self.last = cells;
    }

    /// Into the frame a regrow moved the origin to.
    pub fn shift(&mut self, dx: i32, dz: i32, grid: CellRect) {
        for cells in [&mut self.pending, &mut self.last] {
            *cells = (cells.iter())
                .filter_map(|r| r.shifted(dx, dz).intersection(grid))
                .collect();
        }
    }
}

impl NavigationGraph {
    pub(crate) fn build_deferred_polygons(&mut self, scene: &Scene) {
        let builds = &mut self.polygon_builds;
        let mut pending = crate::bake::merge_overlapping(std::mem::take(&mut builds.pending));
        if pending.is_empty() {
            return;
        }
        pending.extend(builds.read_by_links(&pending));
        self.rebuild_over(scene, &pending, &mut |_| {});
        let rebuilt = pending.iter().map(|&r| self.polygon_rect(r)).collect();
        self.polygon_builds.built(rebuilt);
    }

    #[doc(hidden)]
    pub fn last_rebuilt(&self) -> Rebuilt {
        self.polygon_builds.rebuilt
    }

    /// Bumped by each deferred build.
    pub fn polygon_revision(&self) -> u64 {
        self.polygon_builds.revision
    }

    /// The cells whose polygons were built since `revision`: `None` past one deferred build,
    /// so the caller starts over.
    pub fn polygons_built_since(&self, revision: u64) -> Option<&[CellRect]> {
        let builds = &self.polygon_builds;
        match builds.revision.wrapping_sub(revision) {
            0 => Some(&[]),
            1 => Some(&builds.last),
            _ => None,
        }
    }
}
