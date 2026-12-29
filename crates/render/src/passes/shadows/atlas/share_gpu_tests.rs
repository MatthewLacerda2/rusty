use glam::Vec3;

use super::gpu_fixture::{dark, lamp};
use super::gpu_tests::{block, brightness, looking, RES};
use rusty_scene::create::Primitive;
use rusty_scene::Scene;

/// A box on a floor and 16 bright spots behind it, `under` a point light below the floor.
fn hall(under: Option<bool>) -> Scene {
    let mut scene = dark();
    let floor = Vec3::new(20.0, 0.4, 20.0);
    block(&mut scene, Vec3::new(0.0, -0.2, 0.0), floor);
    block(&mut scene, Vec3::new(0.0, 1.0, 0.0), Vec3::splat(2.0));
    for i in 0..16 {
        let at = Vec3::new((i % 8) as f32 - 3.5, 3.0, -2.0 - (i / 8) as f32);
        lamp(&mut scene, Primitive::SpotLight, at, Vec3::NEG_Y, true);
    }
    if let Some(shadows) = under {
        let at = Vec3::new(0.0, -2.0, 3.0);
        lamp(&mut scene, Primitive::PointLight, at, Vec3::NEG_Y, shadows);
    }
    scene
}

#[test]
fn gpu_a_lamp_under_the_floor_beside_bright_spots_lights_nothing_above_it() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let cam = looking(Vec3::new(0.0, 1.5, 4.0), Vec3::new(0.0, 1.0, 0.0));
    let face = [Vec3::new(0.0, 0.5, 1.0), Vec3::new(0.0, 1.5, 1.0)];
    let mut lit = |under| brightness(&mut r, &hall(under), &cam, &face);
    let (without, open, shadowed) = (lit(None), lit(Some(false)), lit(Some(true)));
    let c = r.frame_counters;
    eprintln!("[under the floor] none {without:?}, open {open:?}, shadowed {shadowed:?}");
    assert_eq!((c.shadowed_lights, c.shadow_lights_dropped), (17, 0));
    for i in 0..face.len() {
        assert!(open[i] > without[i] + 60, "control: it shines through");
        assert!(shadowed[i].abs_diff(without[i]) < 6, "the floor stops it");
    }
}
