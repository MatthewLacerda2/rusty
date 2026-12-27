//! An emitter out of view costs its simulation alone, and is never lost while in view.

use glam::{IVec3, Vec3};

use super::{boxes, rig, Rig};
use crate::passes::particles::gpu::record::GpuParticle;
use crate::Frustum;
use rusty_components::particle::ParticleSimulation;
use rusty_core::curve::Range;
use rusty_scene::Camera;

fn passes(rig: &Rig) -> [u32; 2] {
    let ops = &rig.r.frame_counters.ops;
    [ops.compute_passes, ops.render_passes]
}

fn frames(rig: &mut Rig, n: u32) {
    for _ in 0..n {
        rig.tick();
        rig.render();
        // The read back of the bounds comes with the poll of a later frame.
        let _ = rig.r.device.poll(wgpu::PollType::wait_indefinitely());
    }
}

#[test]
fn gpu_out_of_view_an_emitter_records_its_step_alone() {
    let Some(mut rig) = rig(boxes(ParticleSimulation::Gpu)) else {
        return;
    };
    let away = Camera::new(Vec3::new(0.0, 0.0, 8.0), 90.0, 0.0);
    let toward = std::mem::replace(&mut rig.camera, away);
    rig.edit(|e| e.ensure_initialized());
    rig.render();
    let [_, bare] = passes(&rig);
    for glass in [false, true] {
        if glass {
            rig.glass();
        }
        rig.emit_at(Vec3::ZERO, 10);
        frames(&mut rig, 4);
        assert_eq!(rig.drawn(), 0, "glass {glass}");
        assert_eq!(passes(&rig), [1, bare], "glass {glass}: the step's pass");
        std::mem::swap(&mut rig.camera, &mut toward.clone());
        let away = std::mem::replace(&mut rig.camera, toward.clone());
        frames(&mut rig, 1);
        assert!(rig.drawn() >= 10, "glass {glass}: seen again at once");
        let [compute, render] = passes(&rig);
        assert!(compute > 1 && render > bare, "glass {glass}: it draws");
        rig.camera = away;
        rig.camera.yaw = 90.0;
        frames(&mut rig, 1);
    }
}

/// Chips shot one by one across a narrow view, each entering it a little further on in its
/// tick, the origin shifted on the way.
#[test]
fn gpu_a_frame_that_holds_a_particle_always_draws_the_emitter() {
    let mut e = boxes(ParticleSimulation::Gpu);
    e.direction = Vec3::X;
    e.speed = Range::constant(60.0);
    e.gravity = Vec3::new(-60.0, 0.0, 0.0);
    e.size = Range::constant(0.02);
    e.lifetime = Range::constant(0.3);
    let Some(mut rig) = rig(e) else {
        return;
    };
    rig.camera.fov = 20.0;
    rig.edit(|e| e.ensure_initialized());
    frames(&mut rig, 3);
    let (mut seen, mut unseen, mut from) = (0, 0, Vec3::X * -8.0);
    for tick in 0..160 {
        if tick == 80 {
            let by = rig.scene.shift_origin(IVec3::new(1, 0, 0));
            rig.camera.position += by;
            from += by;
        }
        if tick % 20 == 0 {
            rig.emit_at(from + Vec3::X * (tick as f32 * 0.0065), 1);
        }
        frames(&mut rig, 1);
        let frustum = Frustum::from_view_proj(rig.camera.build_view_projection(1.0));
        let shows = |p: &GpuParticle| {
            let at = Vec3::from(p.position);
            p.alive() && frustum.intersects_aabb(at, at)
        };
        let inside = rig.particles().iter().any(shows);
        assert!(
            !inside || rig.drawn() > 0,
            "tick {tick}: lost while in view"
        );
        seen += u32::from(inside);
        unseen += u32::from(rig.drawn() == 0);
    }
    assert!(seen > 10 && unseen > 60, "both happen: {seen}, {unseen}");
}
