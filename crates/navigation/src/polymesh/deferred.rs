//! A rebake marks the cells whose eroded spans may differ; `build_deferred_polygons` rebuilds the
//! tiles over them (`bake::rebuild`), at once in Play, when the edit settles in the editor. Till
//! then queries read the polygons last built. The gizmo reads `polygons_built_since`.

use std::collections::BTreeSet;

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
    /// A streamed piece's (`bake::sync::pieces`).
    pub waiting: BTreeSet<TileKey>,
    pub ahead: Option<Ahead>,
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

    /// What was started for these is stale.
    pub fn supersede(&mut self, keys: &BTreeSet<TileKey>) {
        self.waiting.retain(|k| !keys.contains(k));
        self.ahead = self.ahead.take().filter(|a| !keys.contains(&a.key));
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
        let pending = crate::bake::merge_overlapping(std::mem::take(&mut builds.pending));
        if pending.is_empty() {
            return;
        }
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
