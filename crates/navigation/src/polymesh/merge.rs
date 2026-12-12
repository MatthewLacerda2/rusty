//! Recast's `rcBuildPolyMesh` past the triangles. A straight corner may merge (Recast refuses it),
//! so a border corner the next tile put there never splits a polygon.

use std::collections::BTreeMap;

use super::triangulate::left_on;
use super::{Poly, MAX_POLY_VERTS, NO_NEIGHBOUR, TILE_EDGE};

type P = (i32, i32);

pub(super) fn merge(tris: &[[u16; 3]], at: &dyn Fn(u16) -> P) -> Vec<Vec<u16>> {
    let mut polys: Vec<Vec<u16>> = tris
        .iter()
        .filter(|t| t[0] != t[1] && t[0] != t[2] && t[1] != t[2])
        .map(|t| t.to_vec())
        .collect();
    loop {
        let mut best: Option<(i64, usize, usize, usize, usize)> = None;
        for j in 0..polys.len() {
            for k in j + 1..polys.len() {
                if let Some((v, ea, eb)) = merge_value(&polys[j], &polys[k], at) {
                    if best.is_none_or(|b| v > b.0) {
                        best = Some((v, j, k, ea, eb));
                    }
                }
            }
        }
        let Some((_, pa, pb, ea, eb)) = best else {
            return polys;
        };
        let (a, b) = (&polys[pa], &polys[pb]);
        let (na, nb) = (a.len(), b.len());
        let mut merged: Vec<u16> = (0..na - 1).map(|i| a[(ea + 1 + i) % na]).collect();
        merged.extend((0..nb - 1).map(|i| b[(eb + 1 + i) % nb]));
        polys[pa] = merged;
        polys.swap_remove(pb);
    }
}

fn merge_value(a: &[u16], b: &[u16], at: &dyn Fn(u16) -> P) -> Option<(i64, usize, usize)> {
    let (na, nb) = (a.len(), b.len());
    if na + nb - 2 > MAX_POLY_VERTS {
        return None;
    }
    let sorted = |p: u16, q: u16| (p.min(q), p.max(q));
    let (ea, eb) = (0..na).find_map(|i| {
        let e = sorted(a[i], a[(i + 1) % na]);
        (0..nb)
            .find(|&j| sorted(b[j], b[(j + 1) % nb]) == e)
            .map(|j| (i, j))
    })?;
    let convex = |p: u16, q: u16, r: u16| left_on(at(p), at(q), at(r));
    if !convex(a[(ea + na - 1) % na], a[ea], b[(eb + 2) % nb]) {
        return None;
    }
    if !convex(b[(eb + nb - 1) % nb], b[eb], a[(ea + 2) % na]) {
        return None;
    }
    let (p, q) = (at(a[ea]), at(a[(ea + 1) % na]));
    let (dx, dz) = (i64::from(q.0 - p.0), i64::from(q.1 - p.1));
    Some((dx * dx + dz * dz, ea, eb))
}

/// `portals` maps an edge's corners, lower first, to the tile side it faces.
pub(super) fn connect(polys: &[(Vec<u16>, u8)], portals: &BTreeMap<(u16, u16), u16>) -> Vec<Poly> {
    let mut edges: BTreeMap<(u16, u16), (usize, usize)> = BTreeMap::new();
    for (p, (vs, _)) in polys.iter().enumerate() {
        for e in 0..vs.len() {
            let (v0, v1) = (vs[e], vs[(e + 1) % vs.len()]);
            if v0 < v1 {
                edges.insert((v0, v1), (p, e));
            }
        }
    }
    let mut out: Vec<Poly> = polys
        .iter()
        .map(|(vs, area)| {
            let mut verts = [0u16; MAX_POLY_VERTS];
            verts[..vs.len()].copy_from_slice(vs);
            Poly {
                verts,
                neis: [NO_NEIGHBOUR; MAX_POLY_VERTS],
                count: vs.len() as u8,
                area: *area,
            }
        })
        .collect();
    for (p, (vs, _)) in polys.iter().enumerate() {
        for e in 0..vs.len() {
            let (v0, v1) = (vs[e], vs[(e + 1) % vs.len()]);
            if v0 > v1 {
                if let Some(&(q, f)) = edges.get(&(v1, v0)) {
                    out[p].neis[e] = q as u16;
                    out[q].neis[f] = p as u16;
                }
            }
        }
    }
    for (p, (vs, _)) in polys.iter().enumerate() {
        for e in 0..vs.len() {
            let (v0, v1) = (vs[e], vs[(e + 1) % vs.len()]);
            if out[p].neis[e] == NO_NEIGHBOUR {
                if let Some(&side) = portals.get(&(v0.min(v1), v0.max(v1))) {
                    out[p].neis[e] = TILE_EDGE | side;
                }
            }
        }
    }
    out
}
