use rapier3d::parry::query::details::{
    contact_support_map_support_map_with_params, NormalConstraints, NormalConstraintsPair,
};
use rapier3d::parry::query::gjk::{GJKResult, VoronoiSimplex};
use rapier3d::parry::query::TrackedContact;
use rapier3d::parry::shape::{
    PackedFeatureId, PolygonalFeature, PolygonalFeatureMap, Shape, ShapeType,
};
use rapier3d::prelude::{Pose, Real, Vector};

use super::face::{self, Face};
use super::Manifold;

/// How much deeper than the shared area the closest point must lie to count: on a flat contact
/// it jumps about the face from tick to tick.
const DEEPER: Real = 1e-4;

/// parry's own limits: the cosine of 1°, and metres squared.
const KEPT_TURN: Real = 0.999_847_7;
const KEPT_SLIDE: Real = 1e-6;

pub(super) fn holds_hull(shape: &dyn Shape) -> bool {
    matches!(
        shape.shape_type(),
        ShapeType::ConvexPolyhedron | ShapeType::Compound
    )
}

type Constraint<'a> = Option<&'a dyn NormalConstraints>;
type Polygonal<'a> = (&'a dyn PolygonalFeatureMap, Real);

pub(super) fn polygons<'a>(
    shape1: &'a dyn Shape,
    shape2: &'a dyn Shape,
) -> Option<(Polygonal<'a>, Polygonal<'a>)> {
    let hull = |s: &dyn Shape| s.shape_type() == ShapeType::ConvexPolyhedron;
    if !hull(shape1) && !hull(shape2) {
        return None;
    }
    shape1
        .as_polygonal_feature_map()
        .zip(shape2.as_polygonal_feature_map())
}

const FLUSH: Real = 1e-3;

/// Between two flush shapes parry's search can end on a normal along the shared face, at a depth
/// of zero, and the bodies sink: they are searched again, moved apart.
fn closest(
    pos12: &Pose,
    map1: &dyn PolygonalFeatureMap,
    map2: &dyn PolygonalFeatureMap,
    reach: Real,
    from: Option<Vector>,
) -> GJKResult {
    let search = |pos12: &Pose, from| {
        let mut simplex = VoronoiSimplex::new();
        contact_support_map_support_map_with_params(pos12, map1, map2, reach, &mut simplex, from)
    };
    let found = search(pos12, from);
    let error = |p1: Vector, p2: Vector, dir: Vector| {
        let far1 = map1.local_support_point(dir).dot(dir);
        let far2 = map2.support_point(pos12, -dir).dot(dir);
        ((far2 - far1) - (p2 - p1).dot(dir)).abs()
    };
    let GJKResult::ClosestPoints(p1, p2, dir) = found else {
        return found;
    };
    let wrong = error(p1, p2, dir);
    let Some(apart) = pos12.translation.try_normalize().filter(|_| wrong > FLUSH) else {
        return found;
    };
    let mut moved = *pos12;
    moved.translation += apart * FLUSH;
    match search(&moved, Some(apart)) {
        GJKResult::ClosestPoints(p1, p2, dir) if error(p1, p2 - apart * FLUSH, dir) < wrong => {
            GJKResult::ClosestPoints(p1, p2 - apart * FLUSH, dir)
        }
        _ => found,
    }
}

/// Whether a face had corners parry drops.
fn meet(
    pos12: &Pose,
    shapes: (&dyn Shape, &dyn Shape),
    (map1, map2): (&dyn PolygonalFeatureMap, &dyn PolygonalFeatureMap),
    (p1, p2): (Vector, Vector),
    (n1, n2): (Vector, Vector),
    manifold: &mut Manifold,
) -> bool {
    let (mut feature1, mut feature2) = (PolygonalFeature::default(), PolygonalFeature::default());
    map1.local_support_feature_toward(n1, p1, &mut feature1);
    map2.local_support_feature_toward(n2, p2, &mut feature2);
    let hull1 = shapes.0.as_convex_polyhedron();
    let hull2 = shapes.1.as_convex_polyhedron();
    let whole = face::is_cut(hull1, &feature1) || face::is_cut(hull2, &feature2);
    if whole {
        let first = Face::new(hull1, &feature1, &Pose::IDENTITY, n1);
        let second = Face::new(hull2, &feature2, pos12, n1);
        face::contacts(pos12, n1, &first, &second, manifold);
    } else {
        let pos21 = pos12.inverse();
        PolygonalFeature::contacts(pos12, &pos21, n1, n2, &feature1, &feature2, manifold, false);
    }
    whole
}

/// parry's `contact_manifold_pfm_pfm`, but a hull's face keeps the corners past its fourth.
pub(super) fn manifold(
    pos12: &Pose,
    (shape1, shape2): (&dyn Shape, &dyn Shape),
    ((map1, round1), (map2, round2)): (Polygonal, Polygonal),
    constraints: (Constraint, Constraint),
    prediction: Real,
    manifold: &mut Manifold,
) {
    if manifold.try_update_contacts_eps(pos12, KEPT_TURN, KEPT_SLIDE) {
        return;
    }
    let reach = prediction + round1 + round2;
    let closest = closest(pos12, map1, map2, reach, manifold.local_n1.try_normalize());
    let old = std::mem::take(&mut manifold.points);
    let (p1, p2, dir) = match closest {
        GJKResult::ClosestPoints(p1, p2, dir) => (p1, p2, dir),
        GJKResult::NoIntersection(dir) => {
            manifold.local_n1 = dir;
            return;
        }
        _ => {
            manifold.local_n1 = Vector::ZERO;
            return;
        }
    };
    let (mut n1, mut n2) = (dir, pos12.rotation.inverse() * -dir);
    let gap = (p2 - p1).dot(dir);
    if !constraints.project_local_normals(pos12, &mut n1, &mut n2) {
        return;
    }
    let local_p2 = pos12.inverse_transform_point(p2);
    let whole = meet(
        pos12,
        (shape1, shape2),
        (map1, map2),
        (p1, local_p2),
        (n1, n2),
        manifold,
    );
    let dists = manifold.points.iter().map(|p| p.dist);
    let deepest = dists.fold(Real::MAX, Real::min);
    if n1 == dir && (!whole || gap < deepest - DEEPER) {
        let unknown = PackedFeatureId::UNKNOWN;
        let closest = TrackedContact::new(p1, local_p2, unknown, unknown, gap);
        manifold.points.push(closest);
    }
    if constraints.0.is_some() || constraints.1.is_some() {
        // A bent normal can read a far point as deep inside.
        (manifold.points).retain(|p| gap >= 0.0 || p.dist >= 0.0 || p.dist >= gap * 5.0);
    }
    for contact in &mut manifold.points {
        contact.local_p1 += n1 * round1;
        contact.local_p2 += n2 * round2;
        contact.dist -= round1 + round2;
    }
    (manifold.local_n1, manifold.local_n2) = (n1, n2);
    manifold.match_contacts(&old);
}
