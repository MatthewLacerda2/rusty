use glam::Vec3;

use super::Occupancy;

// In cells: samples lean toward the solid's middle so a face on a cell boundary marks the
// cell inside it.
const LEAN: f32 = 1.0e-3;
// The most samples along a triangle's edge: an 8 km edge at a 0.25 m cell.
const MAX_SAMPLES: usize = 65_536;

#[derive(Clone, Debug, PartialEq)]
pub struct Solid {
    pub vertices: Vec<Vec3>,
    pub triangles: Vec<[u32; 3]>,
    pub convex: bool,
    /// A collider's, not a render mesh's.
    pub collider: bool,
}

impl Solid {
    pub fn cuboid(lo: Vec3, hi: Vec3) -> Self {
        let vertices = (0..8)
            .map(|i| {
                let pick = |bit: u32, a: f32, b: f32| if i & bit == 0 { a } else { b };
                Vec3::new(
                    pick(1, lo.x, hi.x),
                    pick(2, lo.y, hi.y),
                    pick(4, lo.z, hi.z),
                )
            })
            .collect();
        let triangles = vec![
            [0, 1, 3],
            [0, 3, 2],
            [4, 5, 7],
            [4, 7, 6], // z faces
            [0, 1, 5],
            [0, 5, 4],
            [2, 3, 7],
            [2, 7, 6], // y faces
            [0, 2, 6],
            [0, 6, 4],
            [1, 3, 7],
            [1, 7, 5], // x faces
        ];
        Self {
            vertices,
            triangles,
            convex: true,
            collider: true,
        }
    }

    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        (self.triangles.iter().flatten())
            .filter_map(|&i| self.vertices.get(i as usize).copied())
            .filter(|v| v.is_finite())
            .map(|v| (v, v))
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
    }
}

pub(super) fn mark(grid: &Occupancy, solids: &[Solid]) -> Vec<u64> {
    let [nx, ny, _] = grid.dims;
    let mut solid = Bits(vec![0; grid.dims.iter().product::<usize>().div_ceil(64)]);
    for s in solids {
        spans(grid, s, |x, z, (y0, y1)| {
            for y in y0..=y1 {
                solid.set((z * ny + y) * nx + x);
            }
        });
    }
    solid.0
}

/// The upright runs of cells a solid takes, each by its column and its two ends.
pub(in crate::placement) fn spans(
    grid: &Occupancy,
    s: &Solid,
    mut take: impl FnMut(usize, usize, (usize, usize)),
) {
    let Some((lo, hi)) = s.bounds() else { return };
    let (x0, z0) = (column(grid, lo.x, 0), column(grid, lo.z, 2));
    let (w, d) = (
        column(grid, hi.x, 0) + 1 - x0,
        column(grid, hi.z, 2) + 1 - z0,
    );
    let mut span = vec![(usize::MAX, 0usize); if s.convex { w * d } else { 0 }];
    let middle = (lo + hi) * 0.5;
    for t in &s.triangles {
        let Some(tri) = triangle(s, t) else { continue };
        for_each_cell(grid, tri, middle, |x, y, z| {
            let at = (x.checked_sub(x0).filter(|&dx| dx < w))
                .zip(z.checked_sub(z0))
                .and_then(|(dx, dz)| span.get_mut(dz * w + dx));
            match at {
                Some(c) => *c = (c.0.min(y), c.1.max(y)),
                None => take(x, z, (y, y)),
            }
        });
    }
    for (i, &(y0, y1)) in span.iter().enumerate() {
        if y0 <= y1 {
            take(x0 + i % w, z0 + i / w, (y0, y1.min(grid.dims[1] - 1)));
        }
    }
}

struct Bits(Vec<u64>);

impl Bits {
    fn set(&mut self, i: usize) {
        self.0[i / 64] |= 1 << (i % 64);
    }
}

fn column(grid: &Occupancy, v: f32, axis: usize) -> usize {
    let c = ((v - grid.origin[axis]) / grid.cell).floor().max(0.0) as usize;
    c.min(grid.dims[axis] - 1)
}

fn triangle(s: &Solid, t: &[u32; 3]) -> Option<[Vec3; 3]> {
    let v = t.map(|i| s.vertices.get(i as usize).copied());
    let [a, b, c] = [v[0]?, v[1]?, v[2]?];
    (a.is_finite() && b.is_finite() && c.is_finite()).then_some([a, b, c])
}

fn for_each_cell(
    grid: &Occupancy,
    [a, b, c]: [Vec3; 3],
    middle: Vec3,
    mut f: impl FnMut(usize, usize, usize),
) {
    // Fanned from the corner facing the shortest side, so a sliver costs its area.
    let sides = [b.distance(c), c.distance(a), a.distance(b)];
    let short = (0..3).min_by(|&i, &j| sides[i].total_cmp(&sides[j]));
    let (a, b, c) = match short {
        Some(1) => (b, c, a),
        Some(2) => (c, a, b),
        _ => (a, b, c),
    };
    let steps = |along: f32| {
        let n = (along / (grid.cell * 0.5)).ceil() as usize;
        n.clamp(1, MAX_SAMPLES)
    };
    let n = steps(a.distance(b).max(a.distance(c)));
    let [nx, ny, nz] = grid.dims;
    for i in 0..=n {
        let far = i as f32 / n as f32;
        let (from, to) = (a + (b - a) * far, a + (c - a) * far);
        let across = steps(from.distance(to));
        for j in 0..=across {
            let p = from + (to - from) * (j as f32 / across as f32);
            let p = p + (middle - p).signum() * grid.cell * LEAN;
            let q = ((p - grid.origin) / grid.cell).floor();
            if q.cmplt(Vec3::ZERO).any() {
                continue;
            }
            let (x, y, z) = (q.x as usize, q.y as usize, q.z as usize);
            if x < nx && y < ny && z < nz {
                f(x, y, z);
            }
        }
    }
}
