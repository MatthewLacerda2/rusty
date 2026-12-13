//! Unity's height mesh, kept sparse: where a polygon's detail mesh strays past
//! [`STAND_TOLERANCE`] from its spans, the cell keeps its exact surface for agents' feet.

use glam::{Vec2, Vec3};

use super::TilePolyMesh;
use crate::{SpanGrid, SpanRef, Surface, TileKey};

/// Metres.
pub const STAND_TOLERANCE: f32 = 0.01;

/// `cell`: its tile-local index, row-major.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeightCell {
    pub poly: u16,
    pub cell: u32,
    pub y: f32,
    pub surface: Surface,
}

impl TilePolyMesh {
    /// A kept cell's surface, else the detail mesh's.
    pub(crate) fn stand_height(&self, p: usize, at: Vec3, side: i32) -> f32 {
        let q = self.closest_point(p, at);
        let spacing = 2.0 * self.half;
        let (cx, cz) = ((q.x / spacing).round(), (q.z / spacing).round());
        let (lx, lz) = (
            cx as i32 - (self.corner.0 + 1) / 2,
            cz as i32 - (self.corner.1 + 1) / 2,
        );
        if !(0..side).contains(&lx) || !(0..side).contains(&lz) {
            return q.y;
        }
        let key = (p as u16, (lz * side + lx) as u32);
        let found = self
            .heights
            .binary_search_by_key(&key, |h| (h.poly, h.cell));
        let Ok(i) = found else {
            return q.y;
        };
        let h = self.heights[i];
        let off = Vec2::new(q.x - cx * spacing, q.z - cz * spacing);
        h.y + h
            .surface
            .height(off.clamp(-Vec2::splat(self.half), Vec2::splat(self.half)))
    }
}

impl SpanGrid {
    /// `of[p]`: polygon `p`'s region.
    pub(super) fn height_cells(
        &self,
        m: &TilePolyMesh,
        key: TileKey,
        (of, regions): (&[u32], &super::build::Regions),
    ) -> Vec<HeightCell> {
        let side = self.tiles.side;
        let origin = (
            key.0 * side - self.tiles.origin.0,
            key.1 * side - self.tiles.origin.1,
        );
        let half = 0.5 * self.grid_spacing;
        let mut out = Vec::new();
        for (p, &region) in of.iter().enumerate().take(m.polys.len()) {
            let mut lo = (i32::MAX, i32::MAX);
            let mut hi = (i32::MIN, i32::MIN);
            for &v in m.polys[p].vertices() {
                let v = m.verts[v as usize];
                lo = (lo.0.min(i32::from(v.x)), lo.1.min(i32::from(v.z)));
                hi = (hi.0.max(i32::from(v.x)), hi.1.max(i32::from(v.z)));
            }
            let cells = |a: i32, b: i32| (a / 2 - 1).max(0)..=(b / 2).min(side - 1);
            for lz in cells(lo.1, hi.1) {
                for lx in cells(lo.0, hi.0) {
                    let (gx, gz) = (origin.0 + lx, origin.1 + lz);
                    let c = self.cell_center(gx, gz);
                    for index in self.span_range(gx, gz) {
                        if regions.get(&(index as u32)) != Some(&region) {
                            continue;
                        }
                        let s = SpanRef {
                            gx,
                            gz,
                            index: index as u32,
                        };
                        let cell = (lz * side + lx) as u32;
                        let kept = out
                            .last()
                            .is_some_and(|h: &HeightCell| (h.poly, h.cell) == (p as u16, cell));
                        if !kept && self.strays(m, p, s, (c, half)) {
                            out.push(HeightCell {
                                poly: p as u16,
                                cell,
                                y: self.spans[index].y,
                                surface: self.spans[index].surface,
                            });
                        }
                    }
                }
            }
        }
        out
    }

    /// On a quarter-cell lattice, each point brought onto the polygon.
    fn strays(&self, m: &TilePolyMesh, p: usize, s: SpanRef, (c, half): (Vec3, f32)) -> bool {
        let reach = half * std::f32::consts::SQRT_2 + 1e-4;
        let steps = [-1.0, -0.5, 0.0, 0.5, 1.0];
        let points = steps.iter().flat_map(|&dx| steps.map(|dz| (dx, dz)));
        let mut touched = false;
        let mut worst = 0.0f32;
        for (dx, dz) in points {
            let at = Vec3::new(c.x + dx * half, 0.0, c.z + dz * half);
            let q = m.closest_point(p, at);
            if Vec2::new(q.x - c.x, q.z - c.z).length() > reach {
                continue;
            }
            touched = true;
            worst = worst.max((q.y - self.surface_y(s, q.x, q.z)).abs());
        }
        touched && worst > STAND_TOLERANCE
    }
}
