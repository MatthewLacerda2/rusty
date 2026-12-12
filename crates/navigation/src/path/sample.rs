use glam::Vec3;

use super::super::{in_mask, NavigationGraph, ALL_AREAS};

impl NavigationGraph {
    /// Detour's `findNearestPoly`: the nearest point on a polygon within `max_distance`; ties keep
    /// the lower polygon ref, so the answer is deterministic.
    pub fn sample_position(&self, point: Vec3, max_distance: f32) -> Option<Vec3> {
        self.sample_position_masked(point, max_distance, ALL_AREAS)
    }

    pub fn sample_position_masked(
        &self,
        point: Vec3,
        max_distance: f32,
        mask: u32,
    ) -> Option<Vec3> {
        if max_distance.is_nan() || max_distance < 0.0 || !point.is_finite() {
            return None;
        }
        let reach = max_distance.min(1.0e6);
        let e = Vec3::splat(reach);
        let max_sq = max_distance * max_distance;
        let mut best: Option<(f32, Vec3)> = None;
        for r in self.polygons_near(point - e, point + e) {
            if !in_mask(mask, self.poly_area(r)) {
                continue;
            }
            let p = self.closest_on(r, point);
            let d = p.distance_squared(point);
            if d <= max_sq && best.is_none_or(|(b, _)| d < b) {
                best = Some((d, p));
            }
        }
        best.map(|(_, p)| p)
    }
}
