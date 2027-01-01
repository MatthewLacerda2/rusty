use std::panic::AssertUnwindSafe;

use glam::Vec3;

use super::ranked;
use crate::cubemap::read_cube_shape;
use crate::fixture::{cube_file, first, probes_at, Stage};
use crate::reflection_probes::MAX_REFLECTION_PROBES;
use rusty_scene::Scene;

#[test]
fn a_box_holding_the_camera_ranks_first() {
    let mut scene = probes_at(&[(3.0, "near"), (50.0, "room")]);
    let set = &mut scene.reflection_probes;
    set.set_box(1, Vec3::splat(-60.0), Vec3::splat(60.0));
    assert_eq!(ranked(&set.probes, Vec3::ZERO), vec![1, 0]);
}

#[test]
fn gpu_the_camera_room_keeps_its_probe_past_the_budget() {
    let Some(mut stage) = Stage::compressed() else {
        return;
    };
    let cube = cube_file("budget.ktx2", 4, 70);
    let mut scene = Scene::new();
    let set = &mut scene.reflection_probes;
    for k in 0..MAX_REFLECTION_PROBES + 8 {
        let i = set.add(Vec3::new(2.0 + k as f32, 5.0, 0.0), Vec3::splat(0.4));
        set.set_cubemap(i, cube.clone());
    }
    let room = set.add(Vec3::new(0.0, -90.0, 0.0), Vec3::ONE);
    set.set_box(room, Vec3::splat(-100.0), Vec3::splat(100.0));
    set.set_cubemap(room, cube);
    stage.update_reflection_probes(&scene, Vec3::ZERO);
    let probes = &stage.reflection_probes;
    let p = probes.probe_for(Vec3::new(0.0, -50.0, 0.0));
    assert_ne!(p, 0, "the room's probe is resident");
    assert_eq!(probes.uniforms()[first(p)].center, [0.0, -90.0, 0.0]);
}

#[test]
fn gpu_symmetric_probes_do_not_snap_with_the_camera() {
    let Some(mut stage) = Stage::compressed() else {
        return;
    };
    let (a, b) = (
        cube_file("sym_a.ktx2", 4, 30),
        cube_file("sym_b.ktx2", 4, 60),
    );
    let mut scene = probes_at(&[(-1.0, &a), (1.0, &b)]);
    for i in 0..2 {
        let set = &mut scene.reflection_probes;
        set.set_box(i, Vec3::splat(-3.0), Vec3::splat(3.0));
    }
    let centre_from = |stage: &mut Stage, x: f32| {
        stage.update_reflection_probes(&scene, Vec3::new(x, 0.0, 0.0));
        let probes = &stage.reflection_probes;
        probes.uniforms()[first(probes.probe_for(Vec3::ZERO))].center
    };
    let left = centre_from(&mut stage, -0.5);
    assert_eq!(left, centre_from(&mut stage, 0.5));
    assert_eq!(left, [-1.0, 0.0, 0.0], "the lower scene index");
}

#[test]
fn gpu_a_larger_cube_is_passed_over_and_never_uploaded() {
    let Some(mut stage) = Stage::compressed() else {
        return;
    };
    let (big, small) = (
        cube_file("odd_48.ktx2", 48, 5),
        cube_file("small_4.ktx2", 4, 5),
    );
    let scene = probes_at(&[(-2.0, &big), (2.0, &small)]);
    rusty_test_support::logs::init();
    rusty_test_support::logs::take(); // what earlier code on this thread logged
    let warnings = |stage: &mut Stage| {
        stage.update_reflection_probes(&scene, Vec3::ZERO);
        let logged = rusty_test_support::logs::take();
        logged.iter().filter(|m| m.contains(big.as_str())).count()
    };
    assert_eq!(warnings(&mut stage), 1, "the first frame warns");
    assert_eq!(warnings(&mut stage), 0, "the next frame does not");
    let probes = &stage.reflection_probes;
    assert_eq!(probes.probe_for(Vec3::new(-2.0, 0.0, 0.0)), 0);
    assert_ne!(probes.probe_for(Vec3::new(2.0, 0.0, 0.0)), 0);
    let known = stage.reflection_probes.shapes.get(&big);
    assert_eq!(known, Some(&None), "known as unusable, never read whole");
    assert_eq!(
        stage.reflection_probes.loads, 1,
        "only the small one was read"
    );
    stage.reflection_probes.forget(|path| path == big);
    assert_eq!(
        warnings(&mut stage),
        1,
        "a re-bake reads it and warns again"
    );
}

#[test]
#[cfg(debug_assertions)]
fn gpu_update_refuses_a_cube_that_does_not_fit() {
    let Some(mut stage) = Stage::compressed() else {
        return;
    };
    let path = cube_file("unadmitted_48.ktx2", 48, 5);
    let shape = read_cube_shape(&path).unwrap();
    let scene = probes_at(&[(0.0, &path)]);
    let wanted = [(&scene.reflection_probes.probes[0], shape)];
    let r = &mut stage;
    let shows = |_: &str| true;
    let cubes = (&wanted[..], &[][..]);
    let update = AssertUnwindSafe(|| {
        r.reflection_probes.place(
            (&r.on.gpu.device, &r.on.gpu.queue),
            cubes,
            (&shows, &|_: &str| None),
            u64::MAX,
        )
    });
    let err = std::panic::catch_unwind(update).expect_err("the assert trips");
    let message = (err.downcast_ref::<&str>().map(|m| m.to_string()))
        .or_else(|| err.downcast_ref::<String>().cloned())
        .unwrap_or_default();
    assert!(
        message.contains("every wanted cube was admitted"),
        "{message}"
    );
}
