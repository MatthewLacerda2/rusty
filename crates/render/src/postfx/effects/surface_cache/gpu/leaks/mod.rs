//! Surfaces closer together than a patch is wide, and things that come between them.

mod cover;
mod glow;
mod recess;
mod thin;
mod wall;

use super::rings::{read, taken, wide};
use super::*;

const WHITE: [f32; 3] = [0.8; 3];

/// From one corner to the other.
fn solid(scene: &mut Scene, name: &str, lo: [f32; 3], hi: [f32; 3], colour: [f32; 3]) -> u32 {
    let (lo, hi) = (Vec3::from(lo), Vec3::from(hi));
    ssil::block(scene, name, ((lo + hi) / 2.0, hi - lo), colour)
}

/// Under no light, the volume's own floor sent far off.
fn empty(ambient: f32) -> Scene {
    let mut scene = floor();
    scene.ambient_color = Vec3::splat(ambient);
    let ground = scene.find_entity_by_name("floor").unwrap();
    scene.world.transform_mut(ground).unwrap().position.y = -500.0;
    scene
}

fn lamp(scene: &mut Scene, at: [f32; 3], intensity: f32, range: f32) -> u32 {
    let id = ssil::lamp(scene, at.into(), intensity);
    let mut light = scene.world.light_mut(id).unwrap();
    (light.range, light.cast_shadows) = (range, true);
    id
}

/// At `target` from `away` metres off, up and to its right, through a lens that shows about 6 m.
fn at(scene: &mut Scene, target: Vec3, away: f32) -> Camera {
    let from = target + Vec3::new(0.35, 0.45, 1.0).normalize() * away;
    let way = (target - from).normalize();
    let (yaw, pitch) = (way.z.atan2(way.x), way.y.asin());
    let mut cam = Camera::new(from, yaw.to_degrees(), pitch.to_degrees());
    cam.fov = (2.0 * (3.0 / away).atan().to_degrees()).min(70.0);
    lens(scene, &cam);
    cam
}

fn lens(scene: &mut Scene, cam: &Camera) {
    let id = scene.find_entity_by_name("Camera").unwrap();
    scene.world.camera_mut(id).unwrap().fov = cam.fov;
}

/// What the opaque pass takes there, all told.
fn lit(r: &Renderer, view: &RenderView, cam: &Camera, p: Vec3) -> f32 {
    let (light, share) = taken(r, view, cam, p);
    light.x * share
}
