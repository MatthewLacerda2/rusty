use glam::Vec3;

use super::{pole, set_strength, sunlit, Sway, FURTHEST, TALL};
use crate::gpu::pipelines::surface::cut_depth_tests::{frame, RES};
use crate::Renderer;
use rusty_scene::{Camera, Scene};

fn bounds(r: &mut Renderer, scene: &Scene, id: u32) -> (Vec3, Vec3) {
    r.extract_scene(scene);
    let kept = r.retained.scene(scene.id()).expect("extracted");
    let mut objects = kept.objects();
    let (_, object) = objects.find(|&(o, _)| o == id).expect("the pole");
    object.bounds.expect("a finite box")
}

#[test]
fn gpu_a_plant_beside_the_view_is_drawn_when_its_top_sways_into_it() {
    let sway = Sway::bake("cull");
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    // 90 degrees from the pole's top, a metre to its +X.
    let cam = Camera::new(Vec3::new(3.0, TALL - 0.5, 0.3), 0.0, 0.0);
    let empty = frame(&mut r, &sunlit(FURTHEST), &cam);
    for is_static in [false, true] {
        let mut scene = sunlit(FURTHEST);
        let id = pole(&mut scene, Vec3::ZERO, Some(&sway.0));
        scene.world.set_static(id, is_static);
        set_strength(&mut scene, 0.01);
        assert!(frame(&mut r, &scene, &cam) == empty, "control: outside it");
        set_strength(&mut scene, 2.0);
        let shown = frame(&mut r, &scene, &cam);
        assert!(shown != empty, "static {is_static}: culled as modelled");
    }
}

#[test]
fn gpu_a_plants_bounds_hold_its_sway_and_follow_a_live_strength() {
    let sway = Sway::bake("bounds");
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = sunlit(0.0);
    let id = pole(&mut scene, Vec3::ZERO, Some(&sway.0));
    set_strength(&mut scene, 0.0);
    let half = Vec3::new(0.2, 0.0, 0.2);
    let as_modelled = (-half, half + Vec3::Y * TALL);
    assert_eq!(bounds(&mut r, &scene, id), as_modelled);
    let wide = |reach: f32| {
        let side = Vec3::new(reach, 0.0, reach);
        (as_modelled.0 - side, as_modelled.1 + side)
    };
    for (strength, lean) in [(0.25, 0.25), (0.2, 0.25), (-0.3, 0.5), (0.0, 0.0)] {
        set_strength(&mut scene, strength);
        let kept = bounds(&mut r, &scene, id);
        assert_eq!(kept, wide(lean * TALL), "strength {strength}");
    }
    let own = "plant_sway.strength".to_owned();
    scene.shader_overrides.set(id, own, vec![1.0]);
    assert_eq!(bounds(&mut r, &scene, id), wide(TALL), "its own strength");
    scene.world.transform_mut(id).unwrap().position = Vec3::Y * 9.0;
    let raised = bounds(&mut r, &scene, id);
    assert_eq!(raised.1.x, wide(TALL).1.x, "it leans from its own root");
}

#[test]
fn gpu_a_strength_past_any_box_leaves_the_plant_never_culled() {
    let sway = Sway::bake("endless");
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = sunlit(0.0);
    let id = pole(&mut scene, Vec3::ZERO, Some(&sway.0));
    set_strength(&mut scene, f32::MAX);
    r.extract_scene(&scene);
    let kept = r.retained.scene(scene.id()).expect("extracted");
    let object = kept.objects().find(|&(o, _)| o == id).expect("the pole").1;
    assert_eq!(object.bounds, None);
}
