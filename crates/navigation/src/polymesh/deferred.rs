//! A rebake marks the cells whose eroded spans may differ; `build_deferred_polygons` rebuilds the
//! tiles over them (`bake::rebuild`), at once in Play, when the edit settles in the editor. Till
//! then queries read the polygons last built. The gizmo reads `polygons_built_since`.

use crate::bake::CellRect;
use crate::NavigationGraph;
use rusty_scene::Scene;

#[derive(Default)]
pub(crate) struct PolygonBuilds {
    /// The cells waiting for a rebuild.
    pending: Vec<CellRect>,
    /// Bumped by each deferred build.
    pub revision: u64,
    /// The cells of the tiles the latest deferred build made.
    last: Vec<CellRect>,
}

impl PolygonBuilds {
    pub fn defer(&mut self, changed: &[CellRect]) {
        self.pending.extend_from_slice(changed);
    }
}

impl NavigationGraph {
    /// The tiles a rebake marked, rebuilt.
    pub(crate) fn build_deferred_polygons(&mut self, scene: &Scene) {
        let builds = &mut self.polygon_builds;
        let pending = crate::bake::merge_overlapping(std::mem::take(&mut builds.pending));
        if pending.is_empty() {
            return;
        }
        self.rebuild_over(scene, &pending);
        let rebuilt = pending.iter().map(|&r| self.polygon_rect(r)).collect();
        let builds = &mut self.polygon_builds;
        builds.revision = builds.revision.wrapping_add(1);
        builds.last = rebuilt;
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
