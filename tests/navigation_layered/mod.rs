// The bake-time measurements time the bake with the wall clock; the sim under test
// never reads it. Integration tests sit outside the clock ban's gate.
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the bake-time measurements time the bake with the wall clock (#757)"
)]

mod bridge;
mod building;
mod level;
mod links;
mod measure;
mod rebake;

use glam::{Quat, Vec3};
use rusty::navigation::{NavBounds, NavigationGraph, PolyRef};
use rusty::scene::{ColliderComponent, ColliderShape, Scene};

pub fn add_rotated_box(scene: &mut Scene, center: Vec3, size: Vec3, rot: Quat) -> u32 {
    let id = scene.add_entity("box".to_string());
    scene.world.set_static(id, true);
    if let Some(mut t) = scene.world.transform_mut(id) {
        t.position = center;
        t.rotation = rot;
    }
    let mut col = ColliderComponent::from_mesh_bounds(false, Vec3::ZERO, Vec3::ZERO);
    col.shape = ColliderShape::Box { size };
    scene.world.set_collider(id, Some(col));
    id
}

pub fn add_box(scene: &mut Scene, min: Vec3, max: Vec3) -> u32 {
    add_rotated_box(scene, (min + max) * 0.5, max - min, Quat::IDENTITY)
}

/// A ramp along +x whose top surface rises from `(x0, y0)` to `(x1, y1)` over
/// `z0..z1`: a 0.2-thick box tilted about z.
pub fn add_ramp(scene: &mut Scene, (x0, y0): (f32, f32), (x1, y1): (f32, f32), z: (f32, f32)) {
    let (run, rise) = (x1 - x0, y1 - y0);
    let angle = rise.atan2(run);
    let rot = Quat::from_rotation_z(angle);
    let top_mid = Vec3::new((x0 + x1) * 0.5, (y0 + y1) * 0.5, (z.0 + z.1) * 0.5);
    let center = top_mid - rot * Vec3::new(0.0, 0.1, 0.0);
    let size = Vec3::new((run * run + rise * rise).sqrt(), 0.2, z.1 - z.0);
    add_rotated_box(scene, center, size, rot);
}

pub fn bake(scene: &mut Scene, bounds: NavBounds) -> NavigationGraph {
    scene.nav_settings.bounds = Some(bounds);
    NavigationGraph::from_scene(scene)
}

/// The middle of each polygon of a corridor, at its detail mesh's height.
pub fn centres(g: &NavigationGraph, path: &[PolyRef]) -> Vec<Vec3> {
    let centre = |r: &PolyRef| {
        let m = g.tile_polygons(r.tile).expect("a polygon's tile");
        let p = m.polys[r.poly as usize];
        let n = p.vertices().len() as f32;
        let corners = p.vertices().iter().map(|&v| m.world(m.verts[v as usize]));
        m.closest_point(r.poly as usize, corners.sum::<Vec3>() / n)
    };
    path.iter().map(centre).collect()
}

pub fn heights(g: &NavigationGraph, path: &[PolyRef]) -> Vec<f32> {
    centres(g, path).iter().map(|c| c.y).collect()
}
