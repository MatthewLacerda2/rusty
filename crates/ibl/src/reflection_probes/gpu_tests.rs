use glam::Vec3;

use crate::fixture::{cube_file, first, probes_at, Stage};
use rusty_scene::Scene;

#[test]
fn gpu_a_probe_less_scene_keeps_the_resident_cubes() {
    let Some(mut stage) = Stage::compressed() else {
        return;
    };
    let (a, b) = (
        cube_file("keep_a.ktx2", 4, 40),
        cube_file("keep_b.ktx2", 4, 90),
    );
    let viewport = probes_at(&[(-2.0, &a), (2.0, &b)]);
    stage.update_reflection_probes(&viewport, Vec3::ZERO);
    assert_eq!(stage.reflection_probes.copies, 2);
    stage.rebuilt = false;
    stage.update_reflection_probes(&Scene::new(), Vec3::ZERO);
    assert_eq!(
        stage.reflection_probes.probe_for(Vec3::new(2.0, 0.0, 0.0)),
        0
    );
    stage.update_reflection_probes(&viewport, Vec3::ZERO);
    assert_eq!(stage.reflection_probes.copies, 2, "nothing copied again");
    assert_eq!(stage.reflection_probes.face(), 4, "the largest cube's face");
    assert!(!stage.rebuilt, "the array was not rebuilt");
}

#[test]
fn gpu_probes_sharing_a_cube_keep_their_own_boxes() {
    let Some(mut stage) = Stage::compressed() else {
        return;
    };
    let shared = cube_file("shared.ktx2", 4, 120);
    let scene = probes_at(&[(-2.0, &shared), (2.0, &shared)]);
    stage.update_reflection_probes(&scene, Vec3::ZERO);
    let probes = &stage.reflection_probes;
    assert_eq!(probes.copies, 1, "one cube, one copy");
    let left = probes.probe_for(Vec3::new(-2.0, 0.0, 0.0));
    let right = probes.probe_for(Vec3::new(2.0, 0.0, 0.0));
    assert!(left != 0 && right != 0 && left != right, "{left} {right}");
    let [l, r] = [left, right].map(|p| probes.uniforms()[first(p)]);
    assert_eq!(l.layer, r.layer);
    assert_eq!(l.center, [-2.0, 0.0, 0.0]);
    assert_eq!(r.center, [2.0, 0.0, 0.0]);
    assert_eq!(r.box_min, [1.0, -1.0, -1.0]);
}

#[test]
fn gpu_a_cube_of_another_size_is_left_out() {
    let Some(mut stage) = Stage::compressed() else {
        return;
    };
    let big = cube_file("size_8.ktx2", 8, 10);
    let odd = cube_file("size_3.ktx2", 3, 10);
    let scene = probes_at(&[(-2.0, &big), (2.0, &odd)]);
    stage.update_reflection_probes(&scene, Vec3::ZERO);
    let probes = &stage.reflection_probes;
    assert_ne!(probes.probe_for(Vec3::new(-2.0, 0.0, 0.0)), 0);
    assert_eq!(probes.probe_for(Vec3::new(2.0, 0.0, 0.0)), 0);
}

#[test]
fn gpu_the_face_follows_the_largest_cube() {
    let Some(mut stage) = Stage::compressed() else {
        return;
    };
    let (small, large) = (
        cube_file("face_4.ktx2", 4, 10),
        cube_file("face_16.ktx2", 16, 10),
    );
    let scene = probes_at(&[(-2.0, &small), (2.0, &large)]);
    stage.update_reflection_probes(&scene, Vec3::ZERO);
    let probes = &stage.reflection_probes;
    assert_eq!(probes.face(), 16);
    let small_probe = probes.uniforms()[first(probes.probe_for(Vec3::new(-2.0, 0.0, 0.0)))];
    assert_eq!(small_probe.mip_base, 2.0, "16 halved twice");
}
