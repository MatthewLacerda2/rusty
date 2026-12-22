//! Detour's `createBVTree`, built from the polygons, never saved.

use glam::{Vec2, Vec3};

use super::detail::tri_height;
use super::{PolyVert, TilePolyMesh, MAX_POLY_VERTS};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BvNode {
    pub min: Vec3,
    pub max: Vec3,
    /// A leaf's polygon, or minus the node count of an inner node's subtree.
    pub i: i32,
}

pub(super) fn build(m: &TilePolyMesh) -> Vec<BvNode> {
    let mut items: Vec<BvNode> = (0..m.polys.len())
        .map(|p| {
            let mut pts = m.polys[p].vertices().iter().map(|&v| m.verts[v as usize]);
            let d = m.detail[p];
            let extra = &m.detail_verts[d.vert_base as usize..][..d.vert_count as usize];
            let first = m.world(pts.next().unwrap_or(PolyVert { x: 0, z: 0, y: 0.0 }));
            let (min, max) = pts
                .map(|v| m.world(v))
                .chain(extra.iter().map(|&v| m.detail_world(v)))
                .fold((first, first), |(lo, hi), w| (lo.min(w), hi.max(w)));
            BvNode {
                min,
                max,
                i: p as i32,
            }
        })
        .collect();
    let mut out = Vec::with_capacity(items.len() * 2);
    subdivide(&mut items, &mut out);
    out
}

fn subdivide(items: &mut [BvNode], out: &mut Vec<BvNode>) {
    if items.is_empty() {
        return;
    }
    if items.len() == 1 {
        out.push(items[0]);
        return;
    }
    let (min, max) = items
        .iter()
        .fold((items[0].min, items[0].max), |(lo, hi), n| {
            (lo.min(n.min), hi.max(n.max))
        });
    let at = out.len();
    out.push(BvNode { min, max, i: 0 });
    let span = max - min;
    let axis = match (span.x >= span.y && span.x >= span.z, span.z >= span.y) {
        (true, _) => 0,
        (false, true) => 2,
        _ => 1,
    };
    let centre = |n: &BvNode| (n.min[axis] + n.max[axis]) * 0.5;
    items.sort_by(|a, b| centre(a).total_cmp(&centre(b)).then(a.i.cmp(&b.i)));
    let mid = items.len() / 2;
    let (lo, hi) = items.split_at_mut(mid);
    subdivide(lo, out);
    subdivide(hi, out);
    out[at].i = -((out.len() - at) as i32);
}

impl TilePolyMesh {
    pub fn polygons_in(&self, min: Vec3, max: Vec3) -> Vec<usize> {
        let mut out = Vec::new();
        let mut k = 0;
        while k < self.tree.len() {
            let n = self.tree[k];
            let overlap = n.min.cmple(max).all() && n.max.cmpge(min).all();
            match (n.i >= 0, overlap) {
                (true, true) => out.push(n.i as usize),
                (false, false) => {
                    k += (-n.i) as usize;
                    continue;
                }
                _ => {}
            }
            k += 1;
        }
        out
    }

    /// Detour's `findNearestPoly`, the lower index on a tie.
    pub fn nearest_polygon(&self, centre: Vec3, half_extents: Vec3) -> Option<(usize, Vec3)> {
        let mut best: Option<(f32, usize, Vec3)> = None;
        for p in self.polygons_in(centre - half_extents, centre + half_extents) {
            let q = self.closest_point(p, centre);
            let d = q.distance_squared(centre);
            if best.is_none_or(|(bd, bp, _)| d < bd || (d == bd && p < bp)) {
                best = Some((d, p, q));
            }
        }
        best.map(|(_, p, q)| (p, q))
    }

    pub fn closest_point(&self, p: usize, at: Vec3) -> Vec3 {
        let poly = &self.polys[p];
        let mut corners = [Vec3::ZERO; MAX_POLY_VERTS];
        for (c, &v) in corners.iter_mut().zip(poly.vertices()) {
            *c = self.world(self.verts[v as usize]);
        }
        let flat = closest_flat(&corners[..poly.vertices().len()], at);
        let y = first_height(self.detail_triangles(p), flat).unwrap_or(corners[0].y);
        Vec3::new(flat.x, y, flat.y)
    }
}

pub(super) fn holds(corners: &[Vec3], at: Vec3) -> bool {
    let n = corners.len();
    (0..n).all(|i| {
        let (a, b) = (corners[i], corners[(i + 1) % n]);
        (b.x - a.x) * (at.z - a.z) - (at.x - a.x) * (b.z - a.z) <= 0.0
    })
}

/// On XZ, of the convex outline `corners`.
pub(super) fn closest_flat(corners: &[Vec3], at: Vec3) -> Vec2 {
    let n = corners.len();
    let here = Vec2::new(at.x, at.z);
    if holds(corners, at) {
        return here;
    }
    (0..n)
        .map(|i| closest_on_segment(corners[i], corners[(i + 1) % n], at))
        .min_by(|a, b| {
            let d = |q: &Vec2| q.distance_squared(here);
            d(a).total_cmp(&d(b))
        })
        .unwrap_or(here)
}

/// Of the first triangle holding `at`.
pub(super) fn first_height(tris: impl Iterator<Item = [Vec3; 3]>, at: Vec2) -> Option<f32> {
    let xzy = |v: Vec3| (v.x, v.z, v.y);
    let mut tris = tris;
    tris.find_map(|[a, b, c]| tri_height(xzy(a), xzy(b), xzy(c), (at.x, at.y)))
}

fn closest_on_segment(a: Vec3, b: Vec3, p: Vec3) -> Vec2 {
    let (a, b, p) = (
        Vec2::new(a.x, a.z),
        Vec2::new(b.x, b.z),
        Vec2::new(p.x, p.z),
    );
    let d = b - a;
    let t = match d.length_squared() > 0.0 {
        true => ((p - a).dot(d) / d.length_squared()).clamp(0.0, 1.0),
        false => 0.0,
    };
    a + d * t
}
