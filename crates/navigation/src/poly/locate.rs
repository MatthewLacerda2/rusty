//! Of the polygons holding a point, the highest at most `max_step` above it, else the lowest: a
//! chest-height target lands on the floor under it. Holding none, `snap` takes the nearest on XZ
//! within [`crate::SNAP_RINGS`] cells.

use glam::Vec3;

use std::collections::BTreeMap;

use super::{xz, Corners, PolyRef};
use crate::bake::{CellFrame, CellGrid, CellRect};
use crate::grid::Lattice;
use crate::polymesh::{TilePolyMesh, MAX_POLY_VERTS};
use crate::{NavigationGraph, TileKey};

/// Spans every floor.
const ALL_HEIGHTS: f32 = 1.0e7;

/// What finding a polygon reads of the graph, and no more: threads can share it, where the
/// graph's caches keep it to one.
#[derive(Clone, Copy)]
pub(crate) struct Locator<'a> {
    frame: CellFrame,
    tiles: &'a Lattice,
    polygons: &'a BTreeMap<TileKey, TilePolyMesh>,
    bounds: (Vec3, Vec3),
    max_step: f32,
}

impl CellGrid for Locator<'_> {
    fn cell_frame(&self) -> CellFrame {
        self.frame
    }
}

impl<'a> Locator<'a> {
    pub fn corners(&self, r: PolyRef) -> Corners {
        let mut out = Corners {
            at: [Vec3::ZERO; MAX_POLY_VERTS],
            n: 0,
        };
        let m = self.polygons.get(&r.tile);
        if let Some((m, p)) = m.and_then(|m| Some((m, m.polys.get(r.poly as usize)?))) {
            for (i, &v) in p.vertices().iter().enumerate() {
                out.at[i] = m.world(m.verts[v as usize]);
            }
            out.n = p.vertices().len();
        }
        out
    }

    pub fn closest_on(&self, r: PolyRef, p: Vec3) -> Vec3 {
        match self.polygons.get(&r.tile) {
            Some(m) if (r.poly as usize) < m.polys.len() => m.closest_point(r.poly as usize, p),
            _ => p,
        }
    }

    pub fn polygons_near(&self, lo: Vec3, hi: Vec3) -> Vec<PolyRef> {
        let mut out = Vec::new();
        let s = 2.0 * self.frame.spacing;
        let (min, max) = (
            Vec3::new(self.bounds.0.x - s, lo.y, self.bounds.0.z - s),
            Vec3::new(self.bounds.1.x + s, hi.y, self.bounds.1.z + s),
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
        // A column of tiles at a time: one range over them all walks each whole.
        for x in a.0..=b.0 {
            for (&tile, m) in self.polygons.range((x, a.1)..=(x, b.1)) {
                let found = m.polygons_in(lo, hi).into_iter();
                out.extend(found.map(|p| PolyRef {
                    tile,
                    poly: p as u16,
                }));
            }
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
}

impl NavigationGraph {
    pub(crate) fn locator(&self) -> Locator<'_> {
        Locator {
            frame: self.cell_frame(),
            tiles: &self.tiles,
            polygons: &self.polygons,
            bounds: (
                Vec3::new(self.min_x, 0.0, self.min_z),
                Vec3::new(self.max_x, 0.0, self.max_z),
            ),
            max_step: self.max_step,
        }
    }

    pub(crate) fn polygons_near(&self, lo: Vec3, hi: Vec3) -> Vec<PolyRef> {
        self.locator().polygons_near(lo, hi)
    }

    pub fn poly_under(&self, pos: Vec3) -> Option<PolyRef> {
        self.locator().poly_under(pos)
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
        self.locator()
            .by_floor(near.into_iter().map(|(_, r, y)| (r, y)), pos.y)
    }

    pub(crate) fn point_on(&self, r: PolyRef, pos: Vec3) -> Vec3 {
        self.closest_on(r, pos)
    }
}
