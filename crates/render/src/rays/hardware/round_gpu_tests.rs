use glam::Vec3;

use super::super::gpu_tests::renderer;
use super::super::FAIL;
use super::compact_gpu_tests::{agree, edit, frame, many, structures};
use super::{share, COPIES, TRIS};
use crate::rays::trace_gpu_tests::level_with;
use crate::Renderer;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

/// Every mesh compacted.
fn settle(r: &mut Renderer, scene: &Scene) {
    let settled = (0..100).any(|_| frame(r, scene)[..4] == [0; 4]);
    assert!(settled, "every round ends");
}

/// As when its scene is unloaded.
fn drop_rays(r: &mut Renderer, scene: &Scene) {
    let held = r.retained.scene_mut(scene.id()).expect("extracted");
    held.rays = Default::default();
}

#[test]
fn gpu_a_mesh_joining_or_leaving_mid_round_is_traced_as_it_is_and_compacted_after() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = many(COPIES + 1);
    let ids = scene.world.ids_with_mesh();
    frame(&mut r, &scene);
    let ball = create_entity(&mut scene, "Ball", Some(Primitive::Sphere));
    scene.world.transform_mut(ball).unwrap().position = Vec3::Y;
    assert_eq!(
        frame(&mut r, &scene),
        [1, 1, COPIES, 0, 0],
        "it waits its turn"
    );
    agree(&mut r, &scene, "joined");
    // Sizes asked for and copies made, of meshes now gone.
    scene.world.despawn(ids[0]);
    edit(&mut scene, ids[COPIES], 1.5);
    frame(&mut r, &scene);
    agree(&mut r, &scene, "left");
    settle(&mut r, &scene);
    agree(&mut r, &scene, "settled");
}

#[test]
fn gpu_a_scene_replaced_mid_round_leaves_the_next_one_whole() {
    let Some(mut r) = renderer() else {
        return;
    };
    for steps in 1..6 {
        let gone = many(COPIES + 1);
        for _ in 0..steps {
            frame(&mut r, &gone);
        }
        drop_rays(&mut r, &gone);
        let next = level_with(true);
        settle(&mut r, &next);
        agree(&mut r, &next, "the next scene");
        drop_rays(&mut r, &next);
        r.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        assert_eq!(structures(&r), [0, 0], "after {steps} frames nothing leaks");
    }
}

#[test]
fn a_frame_s_share_ends_at_a_count_or_a_size_and_is_never_nothing() {
    let of = |tris: &[u32]| share(tris.iter().copied());
    assert_eq!(of(&[]), 0);
    assert_eq!(of(&[1; COPIES + 1]), COPIES);
    assert_eq!(of(&[TRIS * 4, 1]), 1, "a large mesh has a frame of its own");
    assert_eq!(of(&[TRIS / 2, TRIS / 2, 1]), 2);
    assert_eq!(of(&[1, u32::MAX, u32::MAX]), 2);
}

#[test]
fn gpu_the_tops_failing_after_a_round_walk_in_the_shader() {
    let Some(mut r) = renderer() else {
        return;
    };
    let scene = many(COPIES);
    frame(&mut r, &scene);
    frame(&mut r, &scene);
    FAIL.set(true);
    r.take_rays(&scene, Some(u32::MAX)).expect("fits");
    r.release_rays();
    FAIL.set(false);
    assert_eq!(r.ray_trees_in_hardware(), 0);
    agree(&mut r, &scene, "walked");
}
