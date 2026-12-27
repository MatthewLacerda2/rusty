//! `Auto` against `Off`, frame by frame through a trial, a switch on and a switch off.

use glam::{Quat, Vec3};

use super::super::gpu_tests::{offscreen, shot, H, W};
use super::gpu_tests::{auto_or_skip, eye, street};
use crate::readback::read_texture_bytes;
use crate::test_gpu::ssil;
use crate::Renderer;
use rusty_components::particle::{EmitterFrame, ParticleEmitterComponent, ParticleSimulation};
use rusty_components::{CollisionResponse, LightMode, Ssil};
use rusty_core::curve::Range;
use rusty_core::frame_stats::CullWhy;
use rusty_core::settings::quality::GpuOcclusionCulling;
use rusty_lighting::occlusion::test_level::block;
use rusty_scene::Scene;

#[derive(Clone, Copy, Debug)]
struct Case {
    ssao: bool,
    ssil: bool,
    taa: bool,
    blur: bool,
}

const PLAIN: Case = Case {
    ssao: false,
    ssil: false,
    taa: false,
    blur: false,
};

fn scene(case: Case) -> (Scene, u32) {
    let mut scene = ssil::floor(match case.ssil {
        true => ssil::on(1.0),
        false => Ssil::default(),
    });
    street(&mut scene, true);
    ssil::lamp(&mut scene, Vec3::new(0.0, 1.5, 1.5), ssil::LAMP);
    for id in scene.world.ids_with_camera() {
        let mut camera = scene.world.camera_mut(id).unwrap();
        (camera.taa_active, camera.motion_blur_active) = (case.taa, case.blur);
        drop(camera);
        let mut volume = scene.world.post_processing_mut(id).unwrap();
        (volume.ssao.active, volume.ssil.active) = (case.ssao, case.ssil);
    }
    // Tops at one depth, where the draw order decides: one flush with the floor, and an unlit
    // one flush with a lit one nearer the eye.
    for (lo, size, unlit) in [
        (Vec3::new(1.0, -1.0, 2.0), Vec3::new(2.0, 1.0, 2.0), false),
        (Vec3::new(-3.0, -1.0, 2.5), Vec3::new(2.0, 1.2, 2.0), false),
        (Vec3::new(-2.5, -1.0, 0.5), Vec3::new(1.0, 1.2, 3.0), true),
    ] {
        let hatch = block(&mut scene, "Hatch", lo, lo + size);
        let light = ssil::point(0.0, LightMode::Realtime);
        scene.world.set_light(hatch, unlit.then_some(light));
    }
    let sparks = scene.add_entity("Sparks".to_string());
    let falling = ParticleEmitterComponent {
        simulation: ParticleSimulation::Gpu,
        collision: CollisionResponse::Bounce,
        lifetime: Range::constant(30.0),
        speed: Range::constant(3.0),
        direction: Vec3::NEG_Y,
        spread: 40.0,
        size: Range::constant(0.3),
        gravity: Vec3::new(0.0, -9.8, 0.0),
        ..Default::default()
    };
    scene.world.set_particles(sparks, Some(falling));
    let frame = EmitterFrame::new(Vec3::new(0.5, 1.2, 1.0), Quat::IDENTITY, Vec3::ONE);
    let mut held = scene.world.particles_mut(sparks).unwrap();
    held.carry_to(frame);
    held.emit_at(frame, 12);
    drop(held);
    (scene, sparks)
}

type Frame = (Vec<u8>, Vec<u8>, CullWhy);

/// The wall turned past, held, and left for the open ground.
fn run(r: &mut Renderer, case: Case, setting: GpuOcclusionCulling) -> Vec<Frame> {
    r.quality.gpu_occlusion_culling = setting;
    let ((mut scene, sparks), mut view) = (scene(case), offscreen(r));
    (0..20)
        .map(|k| {
            let mut held = scene.world.particles_mut(sparks).unwrap();
            held.runtime.gpu.step(1.0 / 30.0);
            drop(held);
            let yaw = [k as f32, 75.0][usize::from(k >= 12)];
            let (px, _) = shot(r, &mut view, &scene, &eye(yaw));
            let depth = read_texture_bytes(&r.device, &r.queue, &view.depth_texture, (W, H), 4);
            (px, depth, r.occlusion_cameras[0].why)
        })
        .collect()
}

fn switches_unseen(case: Case) {
    let Some(mut r) = auto_or_skip() else {
        return;
    };
    let off = run(&mut r, case, GpuOcclusionCulling::Off);
    let auto = run(&mut r, case, GpuOcclusionCulling::Auto);
    let whys: Vec<_> = auto.iter().map(|f| f.2).collect();
    assert_eq!(whys[1], CullWhy::Trial, "{whys:?}");
    assert_eq!(whys[11], CullWhy::HidesEnough, "on: {whys:?}");
    assert!(!whys[19].culls(), "off again: {whys:?}");
    for (k, (a, o)) in auto.iter().zip(&off).enumerate() {
        assert!(a.1 == o.1, "{case:?} frame {k} ({}): the depth moved", a.2);
        assert!(a.0 == o.0, "{case:?} frame {k} ({}): pixels moved", a.2);
    }
    assert!(off[2].0 != off[6].0, "a held picture would prove nothing");
}

#[test]
fn gpu_a_switch_moves_no_pixel_of_a_plain_camera() {
    switches_unseen(PLAIN);
}

#[test]
fn gpu_a_switch_moves_no_pixel_under_ssao() {
    switches_unseen(Case {
        ssao: true,
        ..PLAIN
    });
}

#[test]
fn gpu_a_switch_moves_no_pixel_under_ssil() {
    switches_unseen(Case {
        ssil: true,
        ..PLAIN
    });
}

#[test]
fn gpu_a_switch_moves_no_pixel_under_taa_and_motion_blur() {
    switches_unseen(Case {
        ssao: true,
        ssil: true,
        taa: true,
        blur: true,
    });
}
