//! The half of probe placement that bakes a navmesh; the placement's own tests are `lighting`'s.

use glam::Vec3;

use super::NavigationGraph;
use rusty_lighting::placement::test_level::boxes;
use rusty_lighting::placement::{
    plan_light_probes, plan_reflection_probes, survey, Floors, Layout, ReflectionPlacement,
    ReflectionPlan,
};
use rusty_scene::Scene;

mod light_tests;
mod liquid_tests;
mod reflection_tests;

pub(super) fn plan_on_nav(scene: &Scene) -> Vec<ReflectionPlan> {
    plan_on_nav_from(scene, &[])
}

pub(super) fn plan_on_nav_from(scene: &Scene, starts: &[Vec3]) -> Vec<ReflectionPlan> {
    let floor = floor_on_nav(scene, starts);
    let layout = Layout::of(&boxes(scene));
    let params = ReflectionPlacement::default();
    plan_reflection_probes(
        scene,
        &layout,
        floor.as_ref().map(|f| &f.grid),
        &params,
        &[],
    )
}

/// The light probes 4 m apart.
pub(super) fn light_on_nav(scene: &Scene, starts: &[Vec3]) -> Vec<Vec3> {
    let floor = floor_on_nav(scene, starts);
    plan_light_probes(scene, &Layout::of(&boxes(scene)), floor.as_ref(), 4.0, &[])
}

fn floor_on_nav(scene: &Scene, starts: &[Vec3]) -> Option<Floors> {
    let nav = NavigationGraph::from_scene(scene);
    survey(scene, nav.floor_grid(scene, Some(starts)), 0.5)
}
