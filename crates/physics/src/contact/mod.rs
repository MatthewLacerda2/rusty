#[cfg(test)]
mod exact_tests;
mod face;
#[cfg(test)]
mod face_tests;
#[cfg(test)]
mod fit_tests;
#[cfg(test)]
mod fixture;
mod hull;
#[cfg(test)]
mod hull_tests;
#[cfg(test)]
mod roll_tests;
mod side;
#[cfg(test)]
mod stand_tests;

use rapier3d::parry::query::{
    details::{
        contact_manifolds_composite_shape_composite_shape, contact_manifolds_composite_shape_shape,
        contact_manifolds_trimesh_shape_shapes, NormalConstraints,
    },
    ClosestPoints, Contact, ContactManifold, ContactManifoldsWorkspace, DefaultQueryDispatcher,
    NonlinearRigidMotion, PersistentQueryDispatcher, QueryDispatcher, ShapeCastHit,
    ShapeCastOptions, ShapeDistance, ShapeIntersection, Unsupported,
};
use rapier3d::parry::shape::{Shape, ShapeType};
use rapier3d::prelude::{
    ActiveHooks, ColliderBuilder, ContactData, ContactManifoldData, NarrowPhase, Pose, Real, Vector,
};
use rusty_components::ColliderShape;

type Manifold = ContactManifold<ContactManifoldData, ContactData>;

pub(super) fn narrow_phase() -> NarrowPhase {
    NarrowPhase::with_query_dispatcher(Rolling::default().chain(DefaultQueryDispatcher))
}

/// Builds a `RoundCylinder` with no rounding on a dynamic body, [`Rolling`]'s mark for a side
/// hull, which nothing else builds; else the exact `Cylinder`.
pub(crate) fn cylinder(half_height: Real, radius: Real, dynamic: bool) -> ColliderBuilder {
    if dynamic {
        ColliderBuilder::round_cylinder(half_height, radius, 0.0)
    } else {
        ColliderBuilder::cylinder(half_height, radius)
    }
}

/// Recycled contacts fed energy into rolling bodies: a cylinder or capsule on a dynamic body asks
/// for a solver-contact hook the world never acts on, which keeps its pairs out of recycling.
pub(crate) fn rolling(
    collider: ColliderBuilder,
    shape: &ColliderShape,
    dynamic: bool,
) -> ColliderBuilder {
    let rolls = matches!(
        shape,
        ColliderShape::Cylinder { .. } | ColliderShape::Capsule { .. }
    );
    if dynamic && rolls {
        collider.active_hooks(ActiveHooks::MODIFY_SOLVER_CONTACTS)
    } else {
        collider
    }
}

/// `Unsupported` leaves a pair to the default dispatcher.
#[derive(Default)]
struct Rolling {
    hulls: side::Hulls,
}

fn rolls(shape: &dyn Shape) -> bool {
    shape.shape_type() == ShapeType::Capsule || side::rolling(shape).is_some()
}

impl PersistentQueryDispatcher<ContactManifoldData, ContactData> for Rolling {
    fn contact_manifolds(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
        prediction: Real,
        manifolds: &mut Vec<Manifold>,
        workspace: &mut Option<ContactManifoldsWorkspace>,
    ) -> Result<(), Unsupported> {
        if !rolls(g1) && !rolls(g2) {
            if !hull::holds_hull(g1) && !hull::holds_hull(g2) {
                return Err(Unsupported);
            }
            return self.each_pair(pos12, (g1, g2), prediction, manifolds, workspace);
        }
        // Decided from last tick's normals, before they are cleared.
        let hull1 = side::rolling(g1).filter(|_| side::on_side(manifolds, false));
        let hull2 = side::rolling(g2).filter(|_| side::on_side(manifolds, true));
        let (hull1, hull2) = (
            hull1.and_then(|c| self.hulls.of(c)),
            hull2.and_then(|c| self.hulls.of(c)),
        );
        let s1: &dyn Shape = hull1.as_deref().map_or(g1, |h| h);
        let s2: &dyn Shape = hull2.as_deref().map_or(g2, |h| h);
        // Fresh points every tick: a reused point lags a rolling body and spins it up.
        for manifold in manifolds.iter_mut() {
            manifold.mark_shapes_deformed();
        }
        self.each_pair(pos12, (s1, s2), prediction, manifolds, workspace)
    }

    fn contact_manifold_convex_convex(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
        constraints1: Option<&dyn NormalConstraints>,
        constraints2: Option<&dyn NormalConstraints>,
        prediction: Real,
        manifold: &mut Manifold,
    ) -> Result<(), Unsupported> {
        let constraints = (constraints1, constraints2);
        let Some(polygons) = hull::polygons(g1, g2) else {
            return DefaultQueryDispatcher.contact_manifold_convex_convex(
                pos12,
                g1,
                g2,
                constraints1,
                constraints2,
                prediction,
                manifold,
            );
        };
        hull::manifold(pos12, (g1, g2), polygons, constraints, prediction, manifold);
        Ok(())
    }
}

impl Rolling {
    /// parry's own, but the parts of a mesh or compound come here.
    fn each_pair(
        &self,
        pos12: &Pose,
        (g1, g2): (&dyn Shape, &dyn Shape),
        prediction: Real,
        manifolds: &mut Vec<Manifold>,
        workspace: &mut Option<ContactManifoldsWorkspace>,
    ) -> Result<(), Unsupported> {
        let mesh = |s: &dyn Shape| s.shape_type() == ShapeType::TriMesh;
        match (g1.as_composite_shape(), g2.as_composite_shape()) {
            (Some(c1), Some(c2)) => contact_manifolds_composite_shape_composite_shape(
                self, pos12, c1, c2, prediction, manifolds, workspace,
            ),
            _ if mesh(g1) || mesh(g2) => contact_manifolds_trimesh_shape_shapes(
                self, pos12, g1, g2, prediction, manifolds, workspace,
            ),
            (Some(c1), None) => contact_manifolds_composite_shape_shape(
                self, pos12, c1, g2, prediction, manifolds, workspace, false,
            ),
            (None, Some(c2)) => {
                let pos21 = pos12.inverse();
                contact_manifolds_composite_shape_shape(
                    self, &pos21, c2, g1, prediction, manifolds, workspace, true,
                );
            }
            (None, None) => {
                if manifolds.is_empty() {
                    manifolds.push(Manifold::new());
                }
                let first = &mut manifolds[0];
                return self
                    .contact_manifold_convex_convex(pos12, g1, g2, None, None, prediction, first);
            }
        }
        Ok(())
    }
}

impl QueryDispatcher for Rolling {
    fn intersection_test(
        &self,
        _: &Pose,
        _: &dyn Shape,
        _: &dyn Shape,
    ) -> Result<ShapeIntersection, Unsupported> {
        Err(Unsupported)
    }

    fn distance(
        &self,
        _: &Pose,
        _: &dyn Shape,
        _: &dyn Shape,
    ) -> Result<ShapeDistance, Unsupported> {
        Err(Unsupported)
    }

    fn contact(
        &self,
        _: &Pose,
        _: &dyn Shape,
        _: &dyn Shape,
        _: Real,
    ) -> Result<Option<Contact>, Unsupported> {
        Err(Unsupported)
    }

    fn closest_points(
        &self,
        _: &Pose,
        _: &dyn Shape,
        _: &dyn Shape,
        _: Real,
    ) -> Result<ClosestPoints, Unsupported> {
        Err(Unsupported)
    }

    fn cast_shapes(
        &self,
        _: &Pose,
        _: Vector,
        _: &dyn Shape,
        _: &dyn Shape,
        _: ShapeCastOptions,
    ) -> Result<Option<ShapeCastHit>, Unsupported> {
        Err(Unsupported)
    }

    fn cast_shapes_nonlinear(
        &self,
        _: &NonlinearRigidMotion,
        _: &dyn Shape,
        _: &NonlinearRigidMotion,
        _: &dyn Shape,
        _: Real,
        _: Real,
        _: bool,
    ) -> Result<Option<ShapeCastHit>, Unsupported> {
        Err(Unsupported)
    }
}
