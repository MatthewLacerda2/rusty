//! A lightmapped surface keeps its page under the surface cache.

use super::ssil::baked::bake;
use glam::{Quat, Vec3};
use rusty_components::{LightMode, Ssil};
use rusty_render::test_gpu::ssil::{block, floor, patch, renderer, settled, FLOOR};
use rusty_scene::create::{create_live_light, Primitive};
use rusty_scene::Scene;

/// A sunlit red wall on a white floor, both lightmapped, and a white box baked by neither.
fn lit() -> Scene {
    let mut scene = floor(Ssil::default());
    let wall = (Vec3::new(0.0, 1.5, -6.4), Vec3::new(6.0, 3.0, 0.2));
    block(&mut scene, "wall", wall, [1.0, 0.05, 0.05]);
    let sun = create_live_light(&mut scene, "Sun", Primitive::DirectionalLight);
    let toward = Vec3::new(0.0, -0.5, -1.0).normalize();
    scene.world.transform_mut(sun).unwrap().rotation = Quat::from_rotation_arc(Vec3::NEG_Z, toward);
    scene.world.light_mut(sun).unwrap().mode = LightMode::Baked;
    assert!(bake(&mut scene, "surface_cache") > 0);
    let prop = (Vec3::new(-1.0, 0.5, -5.0), Vec3::new(0.8, 1.0, 0.8));
    block(&mut scene, "prop", prop, [0.9; 3]);
    scene
}

fn cached(scene: &mut Scene, on: bool) {
    for id in scene.world.ids_with_post_processing() {
        let mut volume = scene.world.post_processing_mut(id).unwrap();
        volume.surface_cache.active = on;
    }
}

#[test]
fn gpu_a_lightmapped_floor_draws_as_before_and_an_unbaked_prop_takes_the_cache() {
    let Some(mut r) = renderer() else { return };
    let mut scene = lit();
    let mut shot = |on| {
        cached(&mut scene, on);
        settled(&mut r, &scene, 80)
    };
    let (off, on) = (shot(false), shot(true));
    assert_eq!(patch(&off, FLOOR), patch(&on, FLOOR), "the page alone");
    let prop = Vec3::new(-1.0, 1.0, -4.8);
    let [before, after] = [patch(&off, prop), patch(&on, prop)];
    eprintln!("[surface cache] the prop's top: {before:?} off, {after:?} on");
    assert_ne!(before, after, "the prop has no page");
}
