use std::sync::Arc;

use glam::Vec3;

use super::{pole, set_strength, sunlit, Sway, FURTHEST};
use crate::gpu::pipelines::surface::cut_depth_tests::{frame, RES};
use crate::Renderer;
use rusty_lighting::occlusion::bake_occlusion;
use rusty_scene::create::{create_entity, create_live_light, Primitive};
use rusty_scene::{Camera, Scene};

/// Before the wall, on the side its edge hides a pole at the origin from.
const EYE: Vec3 = Vec3::new(-3.0, 1.6, 6.0);

fn slab(scene: &mut Scene, at: Vec3, scale: Vec3) {
    let id = create_entity(scene, "Slab", Some(Primitive::Box));
    let mut t = scene.world.transform_mut(id).unwrap();
    (t.position, t.scale) = (at, scale);
    drop(t);
    scene.world.set_static(id, true);
}

/// A static pole a metre behind the edge of a wall, hidden at rest from round [`EYE`], and a
/// screen behind it, all under a baked PVS.
fn behind_a_wall(shader: &str) -> Scene {
    let mut scene = sunlit(FURTHEST);
    slab(&mut scene, Vec3::Y * -0.5, Vec3::new(30.0, 1.0, 20.0));
    slab(
        &mut scene,
        Vec3::new(-6.5, 5.0, 1.0),
        Vec3::new(15.0, 10.0, 0.4),
    );
    slab(
        &mut scene,
        Vec3::new(4.0, 3.0, -3.0),
        Vec3::new(12.0, 6.0, 0.4),
    );
    let plant = pole(&mut scene, Vec3::ZERO, Some(shader));
    scene.world.set_static(plant, true);
    set_strength(&mut scene, 0.0);
    let data = bake_occlusion(&scene, 4).0.expect("the wall occludes");
    *scene.occlusion = Some(Arc::new(data));
    scene
}

/// The frame with the PVS and without it.
fn pair(r: &mut Renderer, scene: &mut Scene, cam: &Camera) -> [Vec<u8>; 2] {
    let on = frame(r, scene, cam);
    let pvs = scene.occlusion.take();
    let off = frame(r, scene, cam);
    *scene.occlusion = pvs;
    [on, off]
}

#[test]
fn gpu_a_pvs_never_hides_a_plant_that_sways_out_from_behind_a_wall() {
    let sway = Sway::bake("pvs");
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = behind_a_wall(&sway.0);
    let cam = Camera::new(EYE, -50.0, 5.0);
    let still = frame(&mut r, &scene, &cam);
    let hidden = r.frame_counters.occlusion_culled;
    assert_eq!(hidden, 1, "control: the pole at rest is hidden");
    set_strength(&mut scene, 1.0);
    let [on, off] = pair(&mut r, &mut scene, &cam);
    assert!(off != still, "control: its top leans into view");
    assert!(on == off, "the PVS hid it");
}

#[test]
fn gpu_a_pvs_never_drops_the_shadow_of_a_plant_that_sways_into_a_lamps_light() {
    let sway = Sway::bake("pvs_shadow");
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = behind_a_wall(&sway.0);
    let lamp = create_live_light(&mut scene, "Lamp", Primitive::PointLight);
    scene.world.transform_mut(lamp).unwrap().position = EYE;
    let mut light = scene.world.light(lamp).unwrap().clone();
    (light.range, light.intensity, light.cast_shadows) = (30.0, 200.0, true);
    scene.world.set_light(lamp, Some(light));
    // The screen alone, seen past the pole.
    let cam = Camera::new(Vec3::new(5.0, 3.0, -0.8), -90.0, 0.0);
    let still = frame(&mut r, &scene, &cam);
    let hidden = r.frame_counters.shadow_occlusion_culled;
    assert!(hidden > 0, "control: the lamp's row culls the pole at rest");
    set_strength(&mut scene, 1.0);
    let [on, off] = pair(&mut r, &mut scene, &cam);
    assert!(off != still, "control: its shadow falls on the screen");
    assert!(on == off, "the PVS dropped its shadow");
}
