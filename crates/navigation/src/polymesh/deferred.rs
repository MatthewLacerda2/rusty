//! A rebake drops the touched tiles' polygons and their ring's; a later build makes what is
//! missing. It changes no span, so no `bake_generation`: the gizmo reads `polygons_built_since`.

use std::collections::BTreeSet;

use crate::bake::CellRect;
use crate::{NavigationGraph, TileKey};

#[derive(Default)]
pub(crate) struct PolygonBuilds {
    /// A rebake left tiles without polygons.
    pub deferred: bool,
    /// Bumped by each deferred build.
    pub revision: u64,
    /// The cells of the tiles the latest deferred build made.
    last: Vec<CellRect>,
}

impl NavigationGraph {
    pub(crate) fn defer_polygons_over(&mut self, rects: &[CellRect]) {
        let mut gone = Vec::new();
        for &r in rects {
            for k in self.tiles.keys_over(self.polygon_rect(r)) {
                gone.extend(self.polygons.remove(&k).map(|_| k));
            }
        }
        if !gone.is_empty() {
            self.polygons_changed(Some(gone));
        }
        self.polygon_builds.deferred |= !rects.is_empty();
    }

    /// A test hook: a hand-built graph as a rebake leaves it, every tile's polygons pending.
    #[doc(hidden)]
    pub fn defer_all_polygons(&mut self) {
        self.defer_polygons_over(&[CellRect::all(self)]);
    }

    /// The tiles `defer_polygons_over` left without polygons.
    pub(crate) fn build_deferred_polygons(&mut self) {
        if !std::mem::take(&mut self.polygon_builds.deferred) {
            return;
        }
        let keys = self.tiles.keys().into_iter();
        let missing: BTreeSet<TileKey> = keys.filter(|k| !self.polygons.contains_key(k)).collect();
        self.rebuild_polygons(&missing);
        let builds = &mut self.polygon_builds;
        builds.revision = builds.revision.wrapping_add(1);
        builds.last = missing.iter().map(|&k| self.tiles.span(k)).collect();
    }

    /// Bumped each time deferred polygons are built.
    pub fn polygon_revision(&self) -> u64 {
        self.polygon_builds.revision
    }

    /// The cells whose polygons were built since `revision`: `None` when that is more than one
    /// deferred build ago, so the caller starts over.
    pub fn polygons_built_since(&self, revision: u64) -> Option<&[CellRect]> {
        let builds = &self.polygon_builds;
        match builds.revision.wrapping_sub(revision) {
            0 => Some(&[]),
            1 => Some(&builds.last),
            _ => None,
        }
    }
}
