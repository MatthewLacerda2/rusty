use glam::Vec3;

/// What a cell rectangle needs of a grid: its size and where its cells sit in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellFrame {
    pub width: i32,
    pub height: i32,
    pub spacing: f32,
    /// The world column (in cells) of cell `(0, 0)`.
    pub origin: (i32, i32),
}

impl CellFrame {
    pub fn world_cell(&self, pos: Vec3) -> (i32, i32) {
        let cell = |v: f32, origin: i32| (v / self.spacing).round() as i32 - origin;
        (cell(pos.x, self.origin.0), cell(pos.z, self.origin.1))
    }

    /// Bounds-independent: on the world lattice.
    pub fn cell_center(&self, gx: i32, gz: i32) -> Vec3 {
        let s = self.spacing;
        Vec3::new(
            (self.origin.0 + gx) as f32 * s,
            0.0,
            (self.origin.1 + gz) as f32 * s,
        )
    }
}

/// The runtime graph and a bake's span grid, which share a frame.
pub trait CellGrid {
    fn cell_frame(&self) -> CellFrame;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellRect {
    pub x0: i32,
    pub z0: i32,
    pub x1: i32,
    pub z1: i32,
}

impl CellRect {
    pub fn all(g: &(impl CellGrid + ?Sized)) -> Self {
        let f = g.cell_frame();
        Self {
            x0: 0,
            z0: 0,
            x1: f.width - 1,
            z1: f.height - 1,
        }
    }

    /// The cells a box covers, past the bounds too, so an input's rect stays true when the
    /// bounds grow; `None` for a box that is not finite.
    pub fn covering(g: &(impl CellGrid + ?Sized), lo: Vec3, hi: Vec3) -> Option<Self> {
        let f = g.cell_frame();
        (lo.is_finite() && hi.is_finite()).then(|| {
            let ((x0, z0), (x1, z1)) = (f.world_cell(lo), f.world_cell(hi));
            Self { x0, z0, x1, z1 }
        })
    }

    pub fn shifted(self, dx: i32, dz: i32) -> Self {
        Self {
            x0: self.x0 + dx,
            z0: self.z0 + dz,
            x1: self.x1 + dx,
            z1: self.z1 + dz,
        }
    }

    pub fn grown(self, n: i32) -> Self {
        Self {
            x0: self.x0 - n,
            z0: self.z0 - n,
            x1: self.x1 + n,
            z1: self.z1 + n,
        }
    }

    pub fn clamped(self, g: &(impl CellGrid + ?Sized)) -> Option<Self> {
        self.intersection(Self::all(g))
    }

    pub fn intersection(self, o: Self) -> Option<Self> {
        let r = Self {
            x0: self.x0.max(o.x0),
            z0: self.z0.max(o.z0),
            x1: self.x1.min(o.x1),
            z1: self.z1.min(o.z1),
        };
        (r.x0 <= r.x1 && r.z0 <= r.z1).then_some(r)
    }

    pub fn union(self, o: Self) -> Self {
        Self {
            x0: self.x0.min(o.x0),
            z0: self.z0.min(o.z0),
            x1: self.x1.max(o.x1),
            z1: self.z1.max(o.z1),
        }
    }

    pub fn contains(self, gx: i32, gz: i32) -> bool {
        gx >= self.x0 && gx <= self.x1 && gz >= self.z0 && gz <= self.z1
    }

    pub fn width(self) -> i32 {
        self.x1 - self.x0 + 1
    }

    pub fn cells(self) -> usize {
        (self.width() * (self.z1 - self.z0 + 1)) as usize
    }

    pub fn world_box(self, g: &(impl CellGrid + ?Sized)) -> (Vec3, Vec3) {
        let f = g.cell_frame();
        let half = f.spacing * 0.5;
        let lo = f.cell_center(self.x0, self.z0) - Vec3::new(half, 0.0, half);
        let hi = f.cell_center(self.x1, self.z1) + Vec3::new(half, 0.0, half);
        (lo, hi)
    }
}

pub fn merge_overlapping(mut rects: Vec<CellRect>) -> Vec<CellRect> {
    let mut merged = true;
    while merged {
        merged = false;
        'scan: for i in 0..rects.len() {
            for j in i + 1..rects.len() {
                if rects[i].intersection(rects[j]).is_some() {
                    let other = rects.swap_remove(j);
                    rects[i] = rects[i].union(other);
                    merged = true;
                    break 'scan;
                }
            }
        }
    }
    rects
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::NavigationGraph;

    fn r(x0: i32, z0: i32, x1: i32, z1: i32) -> CellRect {
        CellRect { x0, z0, x1, z1 }
    }

    #[test]
    fn covering_maps_a_box_to_its_cells_past_the_bounds() {
        let g = NavigationGraph::new(0.0, 10.0, 0.0, 10.0, 1.0);
        let c = CellRect::covering(&g, Vec3::new(2.2, 0.0, -5.0), Vec3::new(3.7, 0.0, 1.4));
        assert_eq!(c, Some(r(2, -5, 4, 1)));
        let off = CellRect::covering(&g, Vec3::splat(20.0), Vec3::splat(30.0));
        assert_eq!(
            off.and_then(|c| c.clamped(&g)),
            None,
            "a box past the grid clamps to nothing"
        );
        let nan = CellRect::covering(&g, Vec3::NAN, Vec3::ONE);
        assert_eq!(nan, None, "a box that is not finite covers nothing");
    }

    #[test]
    fn merging_joins_overlaps_and_keeps_disjoint_rects() {
        let rects = vec![r(0, 0, 2, 2), r(8, 8, 9, 9), r(2, 2, 4, 4)];
        let mut out = merge_overlapping(rects);
        out.sort_by_key(|c| (c.x0, c.z0));
        assert_eq!(out, vec![r(0, 0, 4, 4), r(8, 8, 9, 9)]);
    }

    #[test]
    fn world_box_spans_the_cell_squares() {
        let g = NavigationGraph::new(0.0, 10.0, 0.0, 10.0, 1.0);
        let (lo, hi) = r(1, 2, 3, 2).world_box(&g);
        assert_eq!((lo.x, lo.z, hi.x, hi.z), (0.5, 1.5, 3.5, 2.5));
        assert_eq!(r(1, 2, 3, 2).cells(), 3);
    }
}
