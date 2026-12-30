use glam::{EulerRot, Quat, Vec3};

use super::*;
use crate::lightmap::Rays;
use crate::placement::six_levels;
use crate::placement::spaces::Spaces;
use crate::placement::test_level::{block, boxes, plan_static};
use crate::placement::{survey, FitScene, Solid, EYE_HEIGHT};
use rusty_scene::ReflectionProbeSet;

mod captures;
mod limits;
mod rooms;
mod splits;
mod streets;

struct Placed {
    layout: Layout,
    plans: Vec<ReflectionPlan>,
}

/// Metres: coarser than a bake's, for time.
const COARSE: f32 = 0.5;

fn layout(solids: &[Solid], cell: f32) -> Layout {
    Layout {
        spaces: Spaces::find(solids, cell),
        rays: Rays::build(super::super::triangles(solids)),
    }
}

fn place(scene: &Scene) -> Placed {
    place_on(scene, COARSE)
}

/// Its blocks turned as they stand, and actors on the floors of its bounds.
fn place_on(scene: &Scene, cell: f32) -> Placed {
    let solids = crate::placement::spaces::tests::solids(scene);
    let floor = survey(scene, None, 0.5);
    let layout = layout(&solids, cell);
    let params = ReflectionPlacement::default();
    let plans = plan_reflection_probes(
        scene,
        &layout,
        floor.as_ref().map(|f| &f.grid),
        &params,
        &[],
    );
    Placed { layout, plans }
}

impl Placed {
    fn spaces(&self) -> &Spaces {
        self.layout.spaces.as_ref().expect("something solid")
    }

    fn fitted(&self) -> impl Iterator<Item = &ReflectionPlan> {
        self.plans.iter().filter(|p| p.box_projection)
    }

    fn set(&self) -> ReflectionProbeSet {
        ReflectionProbeSet {
            probes: self.plans.iter().map(ReflectionPlan::probe).collect(),
            ..ReflectionProbeSet::default()
        }
    }

    /// The boxes that hold a point.
    fn holding(&self, at: Vec3) -> Vec<&ReflectionPlan> {
        self.fitted().filter(|p| p.probe().contains(at)).collect()
    }
}

fn yaw(plan: &ReflectionPlan) -> f32 {
    plan.rotation.to_euler(EulerRot::YXZ).0.to_degrees()
}

/// A floor, a roof 4 m up and four walls about the ground from `min` to `max`.
fn room(scene: &mut Scene, (x0, z0): (f32, f32), (x1, z1): (f32, f32)) {
    let mut wall = |lo: [f32; 3], hi: [f32; 3]| block(scene, Vec3::from(lo), Vec3::from(hi));
    wall([x0 - 0.3, -0.3, z0 - 0.3], [x1 + 0.3, 0.0, z1 + 0.3]);
    wall([x0 - 0.3, 4.0, z0 - 0.3], [x1 + 0.3, 4.3, z1 + 0.3]);
    wall([x0 - 0.3, 0.0, z0 - 0.3], [x0, 4.0, z1 + 0.3]);
    wall([x1, 0.0, z0 - 0.3], [x1 + 0.3, 4.0, z1 + 0.3]);
    wall([x0, 0.0, z0 - 0.3], [x1, 4.0, z0]);
    wall([x0, 0.0, z1], [x1, 4.0, z1 + 0.3]);
}

fn near(a: Vec3, b: Vec3, by: f32) -> bool {
    (a - b).abs().max_element() <= by
}
