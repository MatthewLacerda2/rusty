use glam::{DVec2, Vec3};

use crate::placement::fit::closed::surfaces;
use crate::placement::occupancy::{Occupancy, Solid};
use rusty_core::collections::{Map, Set};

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
    let corners: Vec<[Vec3; 3]> = (triangles.iter().zip(shut).filter(|t| t.1))
        .map(|(t, _)| t.map(|i| solid.vertices[i as usize]))
        .collect();
    let mut met: Vec<Crossing> = Vec::new();
    for (corners, shell) in corners.iter().zip(shells(&corners)) {
        crossings(frame, *corners, |column, y, way| {
            met.push(Crossing {
                column,
                y,
                way,
                shell,
            })
        });
    }
    let key = |m: &Crossing| (m.column, std::cmp::Reverse(m.way), m.shell);
    met.sort_by(|a, b| {
        let down = a.column.cmp(&b.column).then(b.y.total_cmp(&a.y));
        down.then(key(a).cmp(&key(b)))
    });
    let bare = bare(&met);
    let nx = frame.dims[0];
    let mut deep = 0;
    met.retain(|m| !bare.contains(&m.shell));
    for pair in met.windows(2) {
        let (column, over, next, under) = (pair[0].column, pair[0].y, pair[1].column, pair[1].y);
        deep += pair[0].way;
        if column != next {
            deep = 0;
        } else if deep > 0 {
            let (y0, y1) = ((under - 0.5).ceil().max(0.0), (over - 0.5).floor());
            if y0 <= y1 {
                take(column % nx, column / nx, (y0 as usize, y1 as usize));
            }
        }
    }
}

struct Crossing {
    column: usize,
    y: f32,
    /// 1 where it goes in, else -1.
    way: i32,
    shell: usize,
}

/// Each triangle's surface.
fn shells(corners: &[[Vec3; 3]]) -> Vec<usize> {
    let edges = |t: usize| {
        let at = corners[t].map(|v| (v + Vec3::ZERO).to_array().map(f32::to_bits));
        [(0, 1), (1, 2), (2, 0)].map(|(a, b)| (at[a].min(at[b]), at[a].max(at[b])))
    };
    let mut along: Map<_, Vec<usize>> = Map::default();
    for t in 0..corners.len() {
        for edge in edges(t) {
            along.entry(edge).or_default().push(t);
        }
    }
    let mut of = vec![usize::MAX; corners.len()];
    for first in 0..corners.len() {
        let mut look = vec![first];
        while let Some(t) = look.pop() {
            if of[t] == usize::MAX {
                of[t] = first;
                look.extend(edges(t).iter().filter_map(|e| along.remove(e)).flatten());
            }
        }
    }
    of
}

/// The shells facing inward with no solid around: what stands in such a room is solid.
fn bare(met: &[Crossing]) -> Set<usize> {
    // By most columns: a pillar may pass a ceiling.
    let mut votes: Map<usize, i64> = Map::default();
    for column in met.chunk_by(|a, b| a.column == b.column) {
        let mut deep = 0;
        let mut own: Map<usize, (i32, bool)> = Map::default();
        for m in column {
            let (within, counts) = own.entry(m.shell).or_insert((0, true));
            if *within == 0 {
                *counts = m.way > 0 || deep > 0;
                *votes.entry(m.shell).or_default() += if *counts { -1 } else { 1 };
            }
            *within += m.way;
            deep += if *counts { m.way } else { 0 };
        }
    }
    (votes.into_iter().filter(|v| v.1 > 0).map(|v| v.0)).collect()
}

/// Where each column's middle passes the triangle, in cells.
fn crossings(frame: &Occupancy, corners: [Vec3; 3], mut met: impl FnMut(usize, f32, i32)) {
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
            met(z * nx + x, y as f32, if area < 0.0 { 1 } else { -1 });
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
