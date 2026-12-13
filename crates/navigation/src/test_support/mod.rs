//! Test hooks: the box colliders other crates' navigation tests bake with.

mod baked;

pub use baked::*;

use super::{NavBounds, NavigationGraph};
use glam::{Quat, Vec3};
use rusty_scene::{ColliderComponent, ColliderShape, Scene};

pub fn add_box_with(scene: &mut Scene, min: Vec3, max: Vec3, is_static: bool) -> u32 {
    add_rotated_box(
        scene,
        (min + max) * 0.5,
        max - min,
        Quat::IDENTITY,
        is_static,
    )
}

pub fn add_box(scene: &mut Scene, min: Vec3, max: Vec3) -> u32 {
    add_box_with(scene, min, max, true)
}

pub fn add_rotated_box(
    scene: &mut Scene,
    center: Vec3,
    size: Vec3,
    rot: Quat,
    is_static: bool,
) -> u32 {
    let id = scene.add_entity("box".to_string());
    scene.world.set_static(id, is_static);
    if let Some(mut t) = scene.world.transform_mut(id) {
        t.position = center;
        t.rotation = rot;
    }
    let mut col = ColliderComponent::from_mesh_bounds(false, Vec3::ZERO, Vec3::ZERO);
    col.shape = ColliderShape::Box { size };
    scene.world.set_collider(id, Some(col));
    id
}

/// A 0.1-thick slab whose top is `y = 0`.
pub fn add_floor(scene: &mut Scene, x0: f32, x1: f32, z0: f32, z1: f32) -> u32 {
    add_box(scene, Vec3::new(x0, -0.1, z0), Vec3::new(x1, 0.0, z1))
}

/// 1 m cells, not the 0.25 m default.
pub fn bake_pinned(scene: &mut Scene) -> NavigationGraph {
    scene.nav_settings.bounds = Some(NavBounds::new(0.0, 10.0, 0.0, 10.0));
    scene.nav_settings.grid_spacing = 1.0;
    scene.nav_settings.max_step = 0.5;
    let mut g = NavigationGraph::new(0.0, 10.0, 0.0, 10.0, 1.0);
    g.bake(scene);
    g
}

/// A box `NavMeshObstacle` of `size` centred at `center`; `carve` turns carving
/// on, carving at once rather than after standing still.
pub fn add_obstacle(scene: &mut Scene, center: Vec3, size: Vec3, carve: bool) -> u32 {
    let id = scene.add_entity("obstacle".to_string());
    if let Some(mut t) = scene.world.transform_mut(id) {
        t.position = center;
    }
    let o = rusty_components::NavMeshObstacleComponent {
        size,
        carve,
        carve_only_stationary: false,
        ..Default::default()
    };
    scene.world.set_nav_obstacle(id, Some(o));
    id
}

pub fn add_modifier(scene: &mut Scene, center: Vec3, size: Vec3, area: u8) -> u32 {
    let id = scene.add_entity("modifier".to_string());
    if let Some(mut t) = scene.world.transform_mut(id) {
        t.position = center;
    }
    let v = rusty_components::NavMeshModifierVolumeComponent {
        center: Vec3::ZERO,
        size,
        area,
        ..Default::default()
    };
    scene.world.set_nav_modifier(id, Some(v));
    id
}

/// Its collider bounds follow on their own.
pub fn move_to(scene: &mut Scene, id: u32, position: Vec3) {
    if let Some(mut t) = scene.world.transform_mut(id) {
        t.position = position;
    }
}
