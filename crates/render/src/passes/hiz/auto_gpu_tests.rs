use glam::{Quat, Vec3};

use super::auto::{Pays, RETRY};
use super::cluster_gpu_tests::panel;
use super::gpu_tests::{offscreen, shot, H, W};
use crate::Renderer;
use rusty_core::frame_stats::CullWhy;
use rusty_core::settings::quality::GpuOcclusionCulling;
use rusty_lighting::occlusion::test_level::block;
use rusty_scene::{Camera, Scene};

/// A panel's triangles.
const PANEL: u64 = 8192;

/// Two panels hidden turn the cull on and one keeps it, over one opaque pass.
const FEW: Pays = Pays {
    turn_on: 2 * PANEL - 100,
    stay_on: PANEL - 100,
};

pub(super) fn auto_or_skip() -> Option<Renderer> {
    let mut r = crate::test_gpu::headless_or_skip(W, H)?;
    assert_eq!(r.quality.gpu_occlusion_culling, GpuOcclusionCulling::Auto);
    (r.hiz.min_instances, r.hiz.pays) = (0, FEW);
    Some(r)
}

/// Six panels, behind a wall where `walled`; to the right, open ground.
pub(super) fn street(scene: &mut Scene, walled: bool) {
    let (lo, hi) = (Vec3::new(-9.0, -4.0, -0.2), Vec3::new(5.0, 9.0, 0.2));
    if walled {
        block(scene, "Wall", lo, hi);
    }
    for k in 0..6 {
        let at = Vec3::new(k as f32 * 1.6 - 5.0, 0.0, -3.0);
        panel(scene, &format!("House_{k}"), (at, 1.2, Quat::IDENTITY));
    }
    let lo = Vec3::new(7.0, -1.0, -2.0);
    block(scene, "Kiosk", lo, lo + Vec3::ONE);
}

fn plain(walled: bool) -> Scene {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    street(&mut scene, walled);
    scene
}

pub(super) fn eye(yaw: f32) -> Camera {
    Camera::new(Vec3::new(0.0, 1.0, 8.0), -90.0 + yaw, 0.0)
}

fn why(r: &Renderer) -> CullWhy {
    r.occlusion_cameras[0].why
}

#[test]
fn gpu_a_street_turns_the_cull_on_and_an_open_room_leaves_it_off() {
    for walled in [true, false] {
        let Some(mut r) = auto_or_skip() else {
            return;
        };
        let (scene, mut view) = (plain(walled), offscreen(&r));
        let frames: Vec<_> = (0..12)
            .map(|k| {
                let (_, c) = shot(&mut r, &mut view, &scene, &eye(k as f32 * 0.1));
                (c, r.occlusion_cameras.clone())
            })
            .collect();
        let culled = frames.iter().filter(|(c, _)| c.hiz_tested > 0).count();
        let (c, said) = frames.last().expect("twelve frames");
        assert_eq!(said.len(), 1);
        assert_eq!(said[0].ran, walled);
        if walled {
            assert_eq!(said[0].why, CullWhy::HidesEnough);
            assert!(c.hiz_culled >= 5, "{c:?}");
            assert!(said[0].saved >= Some(FEW.turn_on), "{said:?}");
        } else {
            assert_eq!(said[0].why, CullWhy::HidesLittle);
            assert_eq!((culled, said[0].saved), (1, Some(0)), "one trial: {said:?}");
        }
    }
}

#[test]
fn gpu_under_the_engine_s_own_numbers_a_small_scene_never_tries() {
    let Some(mut r) = auto_or_skip() else {
        return;
    };
    r.hiz.pays = super::auto::PAYS;
    let (scene, mut view) = (plain(true), offscreen(&r));
    for k in 0..6 {
        let (_, c) = shot(&mut r, &mut view, &scene, &eye(k as f32));
        assert_eq!(c.hiz_tested, 0, "frame {k}");
    }
    assert_eq!(why(&r), CullWhy::FewTriangles);
    assert!(view.hiz.cameras.is_empty(), "nor holds a buffer for it");
}

/// Yaws at which the wall's edge uncovers the panels one after another, and back.
fn turn(k: u32) -> f32 {
    let steps = 2 * RETRY;
    let back = k.min(2 * steps - k) as f32 / steps as f32;
    back * 60.0
}

#[test]
fn gpu_a_slow_turn_over_the_edge_and_back_switches_once_each_way() {
    let Some(mut r) = auto_or_skip() else {
        return;
    };
    let (scene, mut view) = (plain(true), offscreen(&r));
    let out = view.color_target_view().unwrap();
    let mut on = Vec::new();
    for k in 0..=4 * RETRY {
        r.render(&mut view, &scene, &eye(turn(k)), &out, false);
        on.push(why(&r) == CullWhy::HidesEnough);
    }
    let flips = on.windows(2).filter(|w| w[0] != w[1]).count();
    assert_eq!(flips, 3, "on at the start, off past the edge, on again");
}

/// Whether the machine keeps up changes no frame: a read lands on its fixed frame.
#[test]
fn gpu_the_frames_culled_do_not_depend_on_when_the_gpu_finishes() {
    let Some(mut r) = auto_or_skip() else {
        return;
    };
    let scene = plain(true);
    let mut run = |wait: bool| -> Vec<_> {
        let mut view = offscreen(&r);
        let out = view.color_target_view().unwrap();
        let mut frame = |k: u32| {
            r.render(&mut view, &scene, &eye(k as f32), &out, false);
            if wait {
                r.wait_idle();
            }
            (r.occlusion_cameras.clone(), r.frame_counters.triangles)
        };
        (0..40).map(&mut frame).collect()
    };
    let (waited, free) = (run(true), run(false));
    assert!(waited == free, "{waited:#?} {free:#?}");
}
