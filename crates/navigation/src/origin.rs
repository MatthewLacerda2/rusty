//! A floating-origin shift of the runtime navmesh. Cells sit on the world lattice, so a
//! shift of whole tiles moves the tiles' keys and keeps every polygon, and nothing is
//! rebaked; under a tile size or spacing that a 1024 m step does not divide, it rebakes.

use glam::Vec3;

use super::NavigationGraph;
use rusty_scene::Scene;

impl NavigationGraph {
    /// After the scene's shift; `sync_changes` before it, so the re-read bake inputs differ
    /// by the shift alone.
    pub fn shift_origin(&mut self, scene: &mut Scene, by: Vec3) {
        if !self.tracks(scene) {
            return;
        }
        let Some(tiles) = self.whole_tiles(by) else {
            self.bake(scene);
            self.static_watch = None;
            self.requests.get_mut().shift_origin(by);
            return;
        };
        self.translate(by, tiles);
        self.shift_baked(scene);
        self.requests.get_mut().shift_origin(by);
    }

    /// `by` in tiles, when it is a whole number of them on x and z.
    pub(crate) fn whole_tiles(&self, by: Vec3) -> Option<(i32, i32)> {
        let tile = self.grid_spacing * self.tiles.side as f32;
        let whole = |v: f32| {
            let n = (v / tile).round();
            (n * tile == v && n.abs() < i32::MAX as f32).then_some(n as i32)
        };
        Some((whole(by.x)?, whole(by.z)?))
    }

    pub(crate) fn translate(&mut self, by: Vec3, tiles: (i32, i32)) {
        self.tiles.shift(tiles);
        (self.min_x, self.max_x) = (self.min_x + by.x, self.max_x + by.x);
        // Never vertical (`FloatingOrigin::plan`): the polygons' heights stay.
        (self.min_z, self.max_z) = (self.min_z + by.z, self.max_z + by.z);
        let waiting = std::mem::take(&mut self.polygon_builds.waiting);
        let moved = |(x, z)| (x + tiles.0, z + tiles.1);
        self.polygon_builds.waiting = waiting.into_iter().map(moved).collect();
        self.polygon_builds.ahead.clear();
        self.offmesh.shift_origin(by);
        // Last: it lands the links, now moved, on the polygons.
        self.shift_polygons(tiles);
    }
}

#[cfg(test)]
#[path = "origin_tests.rs"]
mod origin_tests;
