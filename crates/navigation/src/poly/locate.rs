//! Of the polygons holding a point, the highest at most `max_step` above it, else the lowest: a
//! chest-height target lands on the floor under it. Holding none, `snap` takes the nearest on XZ
//! within [`crate::SNAP_RINGS`] cells.

use glam::Vec3;

use super::{xz, PolyRef};
use crate::bake::CellRect;
use crate::NavigationGraph;

/// Spans every floor.
const ALL_HEIGHTS: f32 = 1.0e7;

impl NavigationGraph {
    pub(crate) fn polygons_near(&self, lo: Vec3, hi: Vec3) -> Vec<PolyRef> {
        let mut out = Vec::new();
        let s = 2.0 * self.grid_spacing;
        let (min, max) = (
            Vec3::new(self.min_x - s, lo.y, self.min_z - s),
            Vec3::new(self.max_x + s, hi.y, self.max_z + s),
        );
        if !(lo.cmple(max).all() && hi.cmpge(min).all()) {
            return out;
        }
        let (lo, hi) = (lo.max(min), hi.min(max));
        let rect = CellRect::covering(self, lo, hi).and_then(|r| r.grown(1).clamped(self));
        let Some(rect) = rect else {
            return out;
        };
        let (a, b) = (
            self.tiles.key_of(rect.x0, rect.z0),
            self.tiles.key_of(rect.x1, rect.z1),
        );
        for (&tile, m) in self.polygons.range((a.0, i32::MIN)..=(b.0, i32::MAX)) {
            if tile.1 < a.1 || tile.1 > b.1 {
                continue;
            }
            let found = m.polygons_in(lo, hi).into_iter();
            out.extend(found.map(|p| PolyRef {
                tile,
                poly: p as u16,
            }));
        }
        out.sort_unstable();
        out
    }

    pub fn poly_under(&self, pos: Vec3) -> Option<PolyRef> {
        if !pos.is_finite() {
            return None;
        }
        let e = Vec3::new(1e-3, ALL_HEIGHTS, 1e-3);
        let held = self
            .polygons_near(pos - e, pos + e)
            .into_iter()
            .filter(|&r| self.corners(r).contains(pos))
            .map(|r| (r, self.closest_on(r, pos).y));
        self.by_floor(held, pos.y)
    }

    pub fn snap(&self, pos: Vec3) -> Option<PolyRef> {
        if let Some(r) = self.poly_under(pos) {
            return Some(r);
        }
        if !pos.is_finite() {
            return None;
        }
        let reach = crate::SNAP_RINGS as f32 * self.grid_spacing;
        let e = Vec3::new(reach, ALL_HEIGHTS, reach);
        let mut near: Vec<(f32, PolyRef, f32)> = self
            .polygons_near(pos - e, pos + e)
            .into_iter()
            .map(|r| {
                let q = self.closest_on(r, pos);
                (xz(q).distance(xz(pos)), r, q.y)
            })
            .filter(|&(d, ..)| d <= reach)
            .collect();
        let least = near.iter().map(|n| n.0).fold(f32::INFINITY, f32::min);
        near.retain(|n| n.0 <= least + 0.01 * self.grid_spacing);
        self.by_floor(near.into_iter().map(|(_, r, y)| (r, y)), pos.y)
    }

    /// Ties to the lower ref.
    fn by_floor(&self, found: impl Iterator<Item = (PolyRef, f32)>, y: f32) -> Option<PolyRef> {
        let reach = y + self.max_step;
        let mut below: Option<(f32, PolyRef)> = None;
        let mut above: Option<(f32, PolyRef)> = None;
        for (r, h) in found {
            if h <= reach {
                if below.is_none_or(|(b, br)| h > b || (h == b && r < br)) {
                    below = Some((h, r));
                }
            } else if above.is_none_or(|(a, ar)| h < a || (h == a && r < ar)) {
                above = Some((h, r));
            }
        }
        below.or(above).map(|(_, r)| r)
    }

    pub(crate) fn point_on(&self, r: PolyRef, pos: Vec3) -> Vec3 {
        self.closest_on(r, pos)
    }
}
