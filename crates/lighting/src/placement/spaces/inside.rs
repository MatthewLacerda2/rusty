use glam::{DVec2, Vec3};

use crate::placement::fit::closed::surfaces;
use crate::placement::occupancy::{Occupancy, Solid};

/// The upright runs of cells inside a mesh's closed surfaces; one that faces inward is a room.
pub(super) fn runs(
    frame: &Occupancy,
    solid: &Solid,
    mut take: impl FnMut(usize, usize, (usize, usize)),
) {
    let sound = |t: &&[u32; 3]| {
        let at = |i: u32| solid.vertices.get(i as usize);
        t.iter().all(|&i| at(i).is_some_and(|v| v.is_finite()))
    };
    let triangles: Vec<[u32; 3]> = solid.triangles.iter().filter(sound).copied().collect();
    let shut = surfaces(&solid.vertices, &triangles);
    let mut met: Vec<(usize, f32, i32)> = Vec::new();
    for (t, _) in triangles.iter().zip(shut).filter(|t| t.1) {
        crossings(frame, t.map(|i| solid.vertices[i as usize]), &mut met);
    }
    met.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.total_cmp(&a.1)).then(a.2.cmp(&b.2)));
    let nx = frame.dims[0];
    let mut deep = 0;
    for pair in met.windows(2) {
        let [(column, over, way), (next, under, _)] = [pair[0], pair[1]];
        deep += way;
        if column != next {
            deep = 0;
        } else if deep > 0 {
            // The cells whose centres lie between.
            let (y0, y1) = ((under - 0.5).ceil().max(0.0), (over - 0.5).floor());
            if y0 <= y1 {
                take(column % nx, column / nx, (y0 as usize, y1 as usize));
            }
        }
    }
}

/// Where each column's middle passes the triangle, in cells, and 1 where it goes in.
fn crossings(frame: &Occupancy, corners: [Vec3; 3], met: &mut Vec<(usize, f32, i32)>) {
    let [nx, _, nz] = frame.dims;
    let of = corners.map(|v| (v - frame.origin) / frame.cell);
    let flat = of.map(|v| DVec2::new(f64::from(v.x), f64::from(v.z)));
    let area = (flat[1] - flat[0]).perp_dot(flat[2] - flat[0]);
    if area == 0.0 {
        return;
    }
    let (lo, hi) = (of[0].min(of[1]).min(of[2]), of[0].max(of[1]).max(of[2]));
    let range = |lo: f32, hi: f32, n: usize| {
        (lo - 0.5).ceil().max(0.0) as usize..((hi + 0.5).floor().max(0.0) as usize).min(n)
    };
    for z in range(lo.z, hi.z, nz) {
        for x in range(lo.x, hi.x, nx) {
            let p = DVec2::new(x as f64 + 0.5, z as f64 + 0.5);
            let beside = [(1, 2), (2, 0), (0, 1)].map(|(a, b)| side(flat[a], flat[b], p));
            if beside.iter().any(|s| s.1 != (area > 0.0)) {
                continue;
            }
            let y: f64 = (0..3)
                .map(|k| beside[k].0 / area * f64::from(of[k].y))
                .sum();
            // Upward faces turn the other way in x and z.
            met.push((z * nx + x, y as f32, if area < 0.0 { 1 } else { -1 }));
        }
    }
}

/// Twice the area to the left of an edge, and whether the point is there: one on the edge is
/// on one side of it for both its triangles.
fn side(a: DVec2, b: DVec2, p: DVec2) -> (f64, bool) {
    let turned = (a.x, a.y) > (b.x, b.y);
    let (from, to) = if turned { (b, a) } else { (a, b) };
    let left = (to - from).perp_dot(p - from);
    match turned {
        true => (-left, left < 0.0),
        false => (left, left >= 0.0),
    }
}
