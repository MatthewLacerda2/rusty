//! Each tile takes in the corners its neighbour keeps on their shared border, so both cut it alike.
//! A corner matches only within `tol` of the edge's height: a bridge never takes in the road's.

use super::compact::{DX, DZ};
use super::contour::EDGE;
use super::simplify::SVert;

#[derive(Clone, Debug)]
pub(super) struct Contour {
    pub area: u8,
    pub region: u32,
    pub verts: Vec<SVert>,
}

fn portal_corners(cs: &[Contour], d: usize) -> Vec<SVert> {
    let code = EDGE + d as u32;
    let mut out = Vec::new();
    for c in cs {
        let n = c.verts.len();
        for i in 0..n {
            let prev = c.verts[(i + n - 1) % n];
            if c.verts[i].nei == code || prev.nei == code {
                out.push(c.verts[i]);
            }
        }
    }
    out
}

pub(super) fn stitch(own: &mut [Contour], side: i32, next: [Option<&[Contour]>; 4], tol: f32) {
    for (d, theirs) in next.iter().enumerate() {
        let Some(theirs) = theirs else {
            continue;
        };
        let back = (d + 2) & 3;
        let points: Vec<SVert> = portal_corners(theirs, back)
            .into_iter()
            .map(|v| SVert {
                x: v.x + DX[d] * side,
                z: v.z + DZ[d] * side,
                ..v
            })
            .collect();
        if !points.is_empty() {
            stitch_side(own, d, &points, tol);
        }
    }
}

fn stitch_side(own: &mut [Contour], d: usize, points: &[SVert], tol: f32) {
    for c in own.iter_mut() {
        for v in &mut c.verts {
            let same = points
                .iter()
                .filter(|p| (p.x, p.z) == (v.x, v.z) && (p.y - v.y).abs() <= tol);
            v.y = same.fold(v.y, |y, p| y.max(p.y));
        }
    }
    let code = EDGE + d as u32;
    for c in own.iter_mut() {
        let mut out = Vec::with_capacity(c.verts.len());
        let n = c.verts.len();
        for i in 0..n {
            let (a, b) = (c.verts[i], c.verts[(i + 1) % n]);
            out.push(a);
            if a.nei != code {
                continue;
            }
            let len = ((b.x - a.x).abs() + (b.z - a.z).abs()) as f32;
            let along = |p: &SVert| ((p.x - a.x).abs() + (p.z - a.z).abs()) as f32;
            let mut inner: Vec<SVert> = points
                .iter()
                .filter(|p| on_segment(a, b, p) && along(p) > 0.0 && along(p) < len)
                .filter(|p| (p.y - (a.y + (b.y - a.y) * along(p) / len)).abs() <= tol)
                .map(|p| SVert { nei: code, ..*p })
                .collect();
            inner.sort_by(|p, q| along(p).total_cmp(&along(q)));
            inner.dedup_by(|q, p| (p.x, p.z) == (q.x, q.z));
            out.extend(inner);
        }
        c.verts = out;
    }
}

fn on_segment(a: SVert, b: SVert, p: &SVert) -> bool {
    let within = |v: i32, lo: i32, hi: i32| lo.min(hi) <= v && v <= lo.max(hi);
    match (a.x == b.x, a.z == b.z) {
        (true, _) => p.x == a.x && within(p.z, a.z, b.z),
        (_, true) => p.z == a.z && within(p.x, a.x, b.x),
        _ => false,
    }
}
