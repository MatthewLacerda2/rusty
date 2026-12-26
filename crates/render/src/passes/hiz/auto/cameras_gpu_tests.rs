use glam::Vec3;

use super::super::gpu_tests::{offscreen, shot};
use super::gpu_tests::{auto_or_skip, eye, street};
use rusty_components::CameraComponent;
use rusty_core::frame_stats::CullWhy;
use rusty_core::settings::quality::GpuOcclusionCulling;
use rusty_lighting::occlusion::test_level::block;
use rusty_scene::{ClearFlags, Scene};

const GUN: u8 = 8;

fn camera(scene: &mut Scene, name: &str, lens: CameraComponent) -> u32 {
    let id = scene.add_entity(name.to_string());
    scene.world.set_camera(id, Some(lens));
    id
}

/// The walled street under the base camera, and an overlay that sees one gun.
fn armed() -> (Scene, [u32; 2]) {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let base = CameraComponent {
        culling_mask: 1,
        ..CameraComponent::default()
    };
    let overlay = CameraComponent {
        render_order: 1,
        clear_flags: ClearFlags::DepthOnly,
        culling_mask: 1 << GUN,
        ..CameraComponent::default()
    };
    let base = camera(&mut scene, "Camera", base);
    let overlay = camera(&mut scene, "GunCamera", overlay);
    street(&mut scene, true);
    let lo = Vec3::new(0.3, 0.2, 6.0);
    let gun = block(&mut scene, "Gun", lo, lo + Vec3::splat(0.3));
    scene.world.set_layer(gun, GUN);
    (scene, [base, overlay])
}

#[test]
fn gpu_each_camera_of_a_stack_answers_for_itself() {
    let Some(mut r) = auto_or_skip() else {
        return;
    };
    let ((mut scene, [base, overlay]), mut view) = (armed(), offscreen(&r));
    for k in 0..10 {
        shot(&mut r, &mut view, &scene, &eye(k as f32 * 0.1));
    }
    let said = |r: &crate::Renderer| -> Vec<_> {
        let cameras = r.occlusion_cameras.iter();
        cameras.map(|c| (c.camera, c.ran, c.why)).collect()
    };
    let gun = (Some(overlay), false, CullWhy::FewTriangles);
    let want = [(Some(base), true, CullWhy::HidesEnough), gun];
    assert_eq!(said(&r), want);
    let flag = |scene: &mut Scene, on| {
        let mut lens = scene.world.camera_mut(base).unwrap();
        lens.use_occlusion_culling = on;
    };
    flag(&mut scene, false);
    shot(&mut r, &mut view, &scene, &eye(1.0));
    assert_eq!(said(&r)[0], (Some(base), false, CullWhy::CameraFlag));
    flag(&mut scene, true);
    shot(&mut r, &mut view, &scene, &eye(1.0));
    assert_eq!(said(&r)[0].2, CullWhy::Trial, "back on, it tries at once");
    for (preset, ran, why) in [
        (GpuOcclusionCulling::Off, false, CullWhy::Off),
        (GpuOcclusionCulling::On, true, CullWhy::On),
    ] {
        r.quality.gpu_occlusion_culling = preset;
        shot(&mut r, &mut view, &scene, &eye(1.0));
        assert_eq!(said(&r)[0], (Some(base), ran, why));
    }
}

/// Neither a trial nor a switch makes a kept list again, and after it a held view's work is one
/// count a frame but for the read, every third.
#[test]
fn gpu_a_held_view_s_trial_and_switch_remake_no_list() {
    let Some(mut r) = auto_or_skip() else {
        return;
    };
    let ((scene, _), mut view) = (armed(), offscreen(&r));
    let frames: Vec<_> = (0..16)
        .map(|_| {
            let (_, c) = shot(&mut r, &mut view, &scene, &eye(0.0));
            (r.occlusion_cameras[0].why, c.ops)
        })
        .collect();
    assert_eq!(frames[1].0, CullWhy::Trial);
    assert_eq!(frames[4].0, CullWhy::HidesEnough);
    for (k, (why, ops)) in frames.iter().enumerate().skip(1) {
        assert_eq!(ops.lists_remade, 0, "frame {k}, {why}");
    }
    let settled = &frames[6..];
    assert!(settled.iter().all(|f| *f == settled[0]), "{settled:#?}");
}
