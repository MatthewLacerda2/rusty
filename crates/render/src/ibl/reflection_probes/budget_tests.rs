use glam::Vec3;

use super::super::gpu_tests::{cube_file, probes_at, renderer, uncompressed};
use super::array_bytes;
use crate::Renderer;
use rusty_scene::Scene;

fn probe_at(r: &Renderer, x: f32) -> u32 {
    r.reflection_probes.probe_for(Vec3::new(x, 0.0, 0.0))
}

#[test]
fn gpu_the_budget_keeps_the_nearest_probes() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let cube = cube_file("budget_4.ktx2", 4, 70);
    let mut scene = probes_at(&[(2.0, &cube), (6.0, "x"), (10.0, &cube)]);
    scene
        .reflection_probes
        .set_cubemap(1, cube_file("budget_b.ktx2", 4, 20));
    scene.lighting_settings.reflections.budget_mb = 0;
    renderer.update_reflection_probes(&scene, Vec3::ZERO);
    assert_ne!(
        probe_at(&renderer, 2.0),
        0,
        "the nearest is kept past a zero budget"
    );
    assert_eq!(probe_at(&renderer, 6.0), 0, "the next is past the budget");
}

#[test]
fn gpu_one_big_cube_does_not_empty_the_resident_set() {
    let Some(mut renderer) = renderer() else {
        return;
    };
    let small = cube_file("pass_small.ktx2", 64, 30);
    let big = cube_file("pass_big.ktx2", 512, 60);
    let far = cube_file("pass_far.ktx2", 64, 90);
    let mut scene = probes_at(&[(0.0, &small), (4.0, &big), (8.0, &far)]);
    scene.lighting_settings.reflections.budget_mb = 1;
    renderer.update_reflection_probes(&scene, Vec3::ZERO);
    assert_eq!(probe_at(&renderer, 4.0), 0, "the big cube is passed over");
    assert_ne!(probe_at(&renderer, 8.0), 0, "the far one still fits");
    assert_eq!(
        renderer.reflection_probes.face(),
        64,
        "the face did not grow"
    );
    assert_eq!(
        renderer.reflection_probes.loads, 2,
        "the big one is never read"
    );
}

fn level(n: usize, name: &str) -> Scene {
    let mut scene = Scene::new();
    for k in 0..n {
        let set = &mut scene.reflection_probes;
        let i = set.add(Vec3::new(4.0 * k as f32, 0.0, 0.0), Vec3::ONE);
        set.set_cubemap(i, cube_file(&format!("{name}_{k}.ktx2"), 64, k as u8));
    }
    scene.lighting_settings.reflections.budget_mb = 2;
    scene
}

#[test]
fn gpu_the_first_frame_reads_only_what_the_array_holds() {
    let Some(mut renderer) = uncompressed() else {
        return;
    };
    let scene = level(60, "first");
    renderer.update_reflection_probes(&scene, Vec3::ZERO);
    let probes = &renderer.reflection_probes;
    assert_eq!(probes.loads, 6, "six shaded, nothing read past the budget");
    assert_eq!(
        probes.shapes.len(),
        6,
        "no header past the full array is read"
    );
}

#[test]
fn gpu_a_walk_through_the_level_stays_within_the_budget() {
    let Some(mut renderer) = uncompressed() else {
        return;
    };
    let scene = level(40, "walk");
    for step in 0..=80 {
        let x = 2.0 * step as f32;
        renderer.update_reflection_probes(&scene, Vec3::new(x, 0.0, 0.0));
        let probes = &renderer.reflection_probes;
        assert!(
            array_bytes(probes.face(), probes.cubes, probes.format()) <= 2 << 20,
            "at {x}"
        );
        let underfoot = (x / 4.0).round().min(39.0) * 4.0;
        assert_ne!(probe_at(&renderer, underfoot), 0, "at {x}");
    }
    assert_eq!(renderer.reflection_probes.loads, 40, "each cube read once");
}

#[test]
fn gpu_pacing_across_the_budget_edge_reads_nothing_again() {
    let Some(mut renderer) = uncompressed() else {
        return;
    };
    let scene = level(20, "pace");
    for x in [10.0, 14.0, 10.0, 14.0, 10.0, 14.0] {
        renderer.update_reflection_probes(&scene, Vec3::new(x, 0.0, 0.0));
    }
    assert_eq!(renderer.reflection_probes.loads, 7, "the seventh read once");
}

#[test]
fn gpu_the_cubes_a_budget_keeps_out_are_wanted_and_with_room_only_what_is_held() {
    let Some(mut renderer) = uncompressed() else {
        return;
    };
    let mut scene = level(20, "wanted");
    let mut held = |scene: &Scene| {
        renderer.update_reflection_probes(scene, Vec3::ZERO);
        let held = renderer.reflection_probes.gpu_bytes();
        (held, renderer.wanted_reflections(scene, held))
    };
    let (few, wanted) = held(&scene);
    assert!(few <= 2 << 20 && wanted > 2 << 20, "{few} held, {wanted}");
    scene.lighting_settings.reflections.budget_mb = 64;
    assert_eq!(held(&scene), (wanted, wanted), "all twenty resident");
}
