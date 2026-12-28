use rapier3d::parry::query::TrackedContact;
use rapier3d::parry::shape::{ConvexPolyhedron, FeatureId, PackedFeatureId, PolygonalFeature};
use rapier3d::prelude::{Pose, Real, Vector, Vector2};

use super::Manifold;

const EDGE_ON: Real = 1e-5;

#[derive(Clone, Copy)]
struct Corner {
    at: Vector,
    flat: Vector2,
    vertex: PackedFeatureId,
    side: PackedFeatureId,
}

/// How far along an edge a side cuts it, and that side.
type Cut<'a> = (Real, &'a Corner, &'a Corner);

/// In the first shape's space.
pub(super) struct Face {
    corners: Vec<Corner>,
    id: PackedFeatureId,
    normal: Vector,
    /// 1 when the corners run counter-clockwise about the contact normal, else -1.
    turn: Real,
}

/// parry keeps a hull face's first four corners, which on a many-sided one lie to one side of
/// its middle: the whole face, when `feature` is such a cut.
fn cut_from<'a>(
    hull: Option<&'a ConvexPolyhedron>,
    feature: &PolygonalFeature,
) -> Option<(&'a ConvexPolyhedron, std::ops::Range<usize>)> {
    let hull = hull?;
    let FeatureId::Face(id) = feature.fid.unpack() else {
        return None;
    };
    let face = hull.faces().get(id as usize)?;
    let first = face.first_vertex_or_edge as usize;
    let count = face.num_vertices_or_edges as usize;
    (count > feature.vertices.len()).then_some((hull, first..first + count))
}

pub(super) fn is_cut(hull: Option<&ConvexPolyhedron>, feature: &PolygonalFeature) -> bool {
    cut_from(hull, feature).is_some()
}

impl Face {
    pub(super) fn new(
        hull: Option<&ConvexPolyhedron>,
        feature: &PolygonalFeature,
        pose: &Pose,
        axis: Vector,
    ) -> Self {
        let (u, v) = axis.any_orthonormal_pair();
        let corner = |at: Vector, vertex, side| {
            let at = pose * at;
            let flat = Vector2::new(at.dot(u), at.dot(v));
            Corner {
                at,
                flat,
                vertex,
                side,
            }
        };
        let corners: Vec<Corner> = match cut_from(hull, feature) {
            Some((hull, range)) => (hull.vertices_adj_to_face()[range.clone()].iter())
                .zip(&hull.edges_adj_to_face()[range])
                .map(|(&v, &e)| {
                    let (vertex, side) = (PackedFeatureId::vertex(v), PackedFeatureId::edge(e));
                    corner(hull.points()[v as usize], vertex, side)
                })
                .collect(),
            None => (0..feature.num_vertices)
                .map(|i| corner(feature.vertices[i], feature.vids[i], feature.eids[i]))
                .collect(),
        };
        let from = corners[0].at;
        let normal = (corners.windows(2))
            .map(|c| (c[0].at - from).cross(c[1].at - from))
            .sum::<Vector>()
            .normalize_or_zero();
        let turn = if normal.dot(axis) < 0.0 { -1.0 } else { 1.0 };
        Self {
            corners,
            id: feature.fid,
            normal,
            turn,
        }
    }

    fn sides(&self) -> impl Iterator<Item = (&Corner, &Corner)> {
        let count = self.corners.len();
        let sides = if count == 2 { 1 } else { count };
        (0..sides).map(move |i| (&self.corners[i], &self.corners[(i + 1) % count]))
    }

    fn inside(&self, (a, b): (&Corner, &Corner), point: Vector2) -> Real {
        (b.flat - a.flat).perp_dot(point - a.flat) * self.turn
    }

    /// From `point` along `axis` to the face; `None` when that misses it.
    fn along(&self, axis: Vector, point: &Corner) -> Option<Real> {
        let facing = self.normal.dot(axis);
        let over = facing.abs() > EDGE_ON
            && (self.sides()).all(|side| self.inside(side, point.flat) >= 0.0);
        over.then(|| self.normal.dot(self.corners[0].at - point.at) / facing)
    }

    /// Where the face's sides cut `a..b`, coming in and going out.
    fn clip<'a>(&'a self, a: &Corner, b: &Corner) -> [Option<Cut<'a>>; 2] {
        let (mut from, mut to): (Option<Cut>, Option<Cut>) = (None, None);
        for (p, q) in self.sides() {
            let (da, db) = (self.inside((p, q), a.flat), self.inside((p, q), b.flat));
            if da < 0.0 && db < 0.0 {
                return [None, None];
            }
            let t = da / (da - db);
            if da < 0.0 && from.is_none_or(|(best, ..)| t > best) {
                from = Some((t, p, q));
            } else if db < 0.0 && to.is_none_or(|(best, ..)| t < best) {
                to = Some((t, p, q));
            }
        }
        let start = from.map_or(0.0, |(t, ..)| t);
        let end = to.map_or(1.0, |(t, ..)| t);
        if start > end {
            return [None, None];
        }
        [from, to]
    }
}

/// The corners of the area two faces share.
pub(super) fn contacts(
    pos12: &Pose,
    axis: Vector,
    first: &Face,
    second: &Face,
    manifold: &mut Manifold,
) {
    let mut push = |p1: Vector, p2: Vector, fid1, fid2| {
        let (local_p2, dist) = (pos12.inverse_transform_point(p2), (p2 - p1).dot(axis));
        let contact = TrackedContact::new(p1, local_p2, fid1, fid2, dist);
        manifold.points.push(contact);
    };
    for c in &first.corners {
        if let Some(gap) = second.along(axis, c) {
            push(c.at, c.at + axis * gap, c.vertex, second.id);
        }
    }
    for c in &second.corners {
        if let Some(gap) = first.along(axis, c) {
            push(c.at + axis * gap, c.at, first.id, c.vertex);
        }
    }
    // The smaller face may be a mere segment.
    let swapped = second.corners.len() > first.corners.len();
    let (outer, inner) = if swapped {
        (second, first)
    } else {
        (first, second)
    };
    for (a, b) in inner.sides() {
        for (t, p, q) in outer.clip(a, b).into_iter().flatten() {
            let on_inner = a.at.lerp(b.at, t);
            let flat = a.flat.lerp(b.flat, t);
            let along = q.flat - p.flat;
            let s = (flat - p.flat).dot(along) / along.length_squared();
            let on_outer = p.at.lerp(q.at, s);
            if swapped {
                push(on_inner, on_outer, a.side, p.side);
            } else {
                push(on_outer, on_inner, p.side, a.side);
            }
        }
    }
}
