//! Recast's detail mesh. An edge is sampled from its lower corner, so both polygons on it (and
//! both tiles on a border) add the same points.

use super::{DetailVert, PolyVert};

pub(super) const MAX_EDGE_EXTRA: usize = 8;
/// With [`MAX_EDGE_EXTRA`] on six edges, within Detour's 255 vertices and triangles.
pub(super) const MAX_DETAIL_EXTRA: usize = 48;

#[derive(Clone, Copy, Debug)]
pub(super) struct Sample {
    pub x: i32,
    pub z: i32,
    pub y: f32,
}

type Pt = (f32, f32, f32);

fn area2(a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> f32 {
    (b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1)
}

pub(super) fn strictly_inside(poly: &[PolyVert], x: i32, z: i32) -> bool {
    let n = poly.len();
    let side = |i: usize| {
        let (a, b) = (poly[i], poly[(i + 1) % n]);
        let cross = i64::from(b.x as i32 - a.x as i32) * i64::from(z - a.z as i32)
            - i64::from(x - a.x as i32) * i64::from(b.z as i32 - a.z as i32);
        cross.signum()
    };
    let first = side(0);
    first != 0 && (1..n).all(|i| side(i) == first)
}

pub(super) fn edge_points(
    a: PolyVert,
    b: PolyVert,
    height_at: &dyn Fn(f32, f32, f32) -> Option<f32>,
    tol: f32,
) -> Vec<DetailVert> {
    let (a, b) = match (a.x, a.z) <= (b.x, b.z) {
        true => (a, b),
        false => (b, a),
    };
    let (dx, dz) = (
        i32::from(b.x) - i32::from(a.x),
        i32::from(b.z) - i32::from(a.z),
    );
    let n = ((((dx * dx + dz * dz) as f32).sqrt() * 0.5).ceil() as i32).max(1);
    let at = |k: i32| {
        let x = f32::from(a.x) + (dx * k) as f32 / n as f32;
        let z = f32::from(a.z) + (dz * k) as f32 / n as f32;
        let near = a.y + (b.y - a.y) * k as f32 / n as f32;
        (x, z, height_at(x, z, near))
    };
    let samples: Vec<(f32, f32, Option<f32>)> = (0..=n).map(at).collect();
    let last = n as usize;
    let y = |k: usize| match k {
        0 => a.y,
        k if k == last => b.y,
        k => samples[k].2.unwrap_or(0.0),
    };
    let mut keep = vec![0usize, last];
    while keep.len() - 2 < MAX_EDGE_EXTRA {
        let Some((slot, k)) = worst_gap(&samples, &keep, &y, tol) else {
            break;
        };
        keep.insert(slot, k);
    }
    keep[1..keep.len() - 1]
        .iter()
        .map(|&k| DetailVert {
            x: samples[k].0,
            z: samples[k].1,
            y: y(k),
        })
        .collect()
}

/// The sample farthest past `tol` from its kept neighbours' line: its slot in `keep`, its index.
fn worst_gap(
    samples: &[(f32, f32, Option<f32>)],
    keep: &[usize],
    y: &dyn Fn(usize) -> f32,
    tol: f32,
) -> Option<(usize, usize)> {
    let mut worst: Option<(f32, usize, usize)> = None;
    for w in 0..keep.len() - 1 {
        let (k0, k1) = (keep[w], keep[w + 1]);
        for (k, s) in samples.iter().enumerate().take(k1).skip(k0 + 1) {
            let Some(h) = s.2 else {
                continue;
            };
            let line = y(k0) + (y(k1) - y(k0)) * (k - k0) as f32 / (k1 - k0) as f32;
            let err = (h - line).abs();
            if err > tol && worst.is_none_or(|(e, _, _)| err > e) {
                worst = Some((err, w + 1, k));
            }
        }
    }
    worst.map(|(_, slot, k)| (slot, k))
}

pub(super) fn detail(
    poly: &[PolyVert],
    edges: &[DetailVert],
    candidates: &[Sample],
    (tol, reach): (f32, f32),
) -> (Vec<DetailVert>, Vec<[u8; 3]>) {
    let mut pts: Vec<Pt> = poly
        .iter()
        .map(|v| (f32::from(v.x), f32::from(v.z), v.y))
        .collect();
    let mut tris = fan(&pts);
    let samples = layer(&pts, &tris, candidates, reach);
    let mut extra = Vec::new();
    for e in edges {
        split(&mut pts, &mut tris, (e.x, e.z, e.y));
        extra.push(*e);
    }
    let mut used = vec![false; samples.len()];
    for _ in 0..MAX_DETAIL_EXTRA {
        let mut worst: Option<(f32, usize)> = None;
        for (k, s) in samples.iter().enumerate() {
            let Some(h) = height(&pts, &tris, (s.x as f32, s.z as f32)) else {
                continue;
            };
            let err = (h - s.y).abs();
            if !used[k] && err > tol && worst.is_none_or(|(w, _)| err > w) {
                worst = Some((err, k));
            }
        }
        let Some((_, k)) = worst else {
            break;
        };
        used[k] = true;
        let s = samples[k];
        split(&mut pts, &mut tris, (s.x as f32, s.z as f32, s.y));
        extra.push(DetailVert {
            x: s.x as f32,
            z: s.z as f32,
            y: s.y,
        });
    }
    (extra, tris)
}

fn split(pts: &mut Vec<Pt>, tris: &mut Vec<[u8; 3]>, p: Pt) {
    let at = pts.len() as u8;
    pts.push(p);
    let mut next = Vec::with_capacity(tris.len() + 2);
    for &t in tris.iter() {
        let Some(w) = weights(
            pts[t[0] as usize],
            pts[t[1] as usize],
            pts[t[2] as usize],
            (p.0, p.1),
        ) else {
            next.push(t);
            continue;
        };
        // A piece's area is the weight of the corner it leaves out.
        for (sub, w) in [
            ([t[0], t[1], at], w[2]),
            ([t[1], t[2], at], w[0]),
            ([t[2], t[0], at], w[1]),
        ] {
            if w > EPS {
                next.push(sub);
            }
        }
    }
    *tris = next;
}

/// Per cell, the span nearest the polygon's own surface: not a deck above or a road below.
fn layer(pts: &[Pt], tris: &[[u8; 3]], candidates: &[Sample], reach: f32) -> Vec<Sample> {
    let mut out: Vec<(Sample, f32)> = Vec::new();
    for c in candidates {
        let Some(h) = height(pts, tris, (c.x as f32, c.z as f32)) else {
            continue;
        };
        let gap = (c.y - h).abs();
        if gap > reach {
            continue;
        }
        match out.last_mut().filter(|(s, _)| (s.x, s.z) == (c.x, c.z)) {
            Some(best) if gap < best.1 => *best = (*c, gap),
            Some(_) => {}
            None => out.push((*c, gap)),
        }
    }
    out.into_iter().map(|(s, _)| s).collect()
}

fn fan(pts: &[Pt]) -> Vec<[u8; 3]> {
    let n = pts.len();
    let xz = |i: usize| (pts[i].0, pts[i].1);
    let tris_from = |apex: usize| -> Vec<[u8; 3]> {
        (1..n - 1)
            .map(|k| [apex, (apex + k) % n, (apex + k + 1) % n])
            .filter(|t| area2(xz(t[0]), xz(t[1]), xz(t[2])) != 0.0)
            .map(|t| t.map(|i| i as u8))
            .collect()
    };
    (0..n)
        .map(tris_from)
        .max_by_key(Vec::len)
        .unwrap_or_default()
}

/// An edge sample is computed in floats, a hair off its edge.
const EPS: f32 = 1e-4;

fn weights(a: Pt, b: Pt, c: Pt, p: (f32, f32)) -> Option<[f32; 3]> {
    let (fa, fb, fc) = ((a.0, a.1), (b.0, b.1), (c.0, c.1));
    let whole = area2(fa, fb, fc);
    if whole == 0.0 {
        return None;
    }
    let (wa, wb) = (area2(fb, fc, p) / whole, area2(fc, fa, p) / whole);
    let w = [wa, wb, 1.0 - wa - wb];
    w.iter().all(|&v| v >= -EPS).then_some(w)
}

fn height(pts: &[Pt], tris: &[[u8; 3]], p: (f32, f32)) -> Option<f32> {
    let at = |i: u8| pts[i as usize];
    tris.iter()
        .find_map(|t| tri_height(at(t[0]), at(t[1]), at(t[2]), p))
}

pub(super) fn tri_height(a: Pt, b: Pt, c: Pt, p: (f32, f32)) -> Option<f32> {
    let w = weights(a, b, c, p)?;
    Some(w[0] * a.2 + w[1] * b.2 + w[2] * c.2)
}
