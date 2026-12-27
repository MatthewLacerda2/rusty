//! What a camera records for an emitter, by its material.

use glam::Vec3;

use super::{boxes, rig, DT};
use crate::passes::particles::gpu::forces_tests::read;
use rusty_components::particle::{EmitShape, ParticleSimulation};
use rusty_components::ParticleRenderMode;
use rusty_core::curve::Range;

#[test]
fn gpu_only_a_transparent_material_sorts_and_empty_slots_are_never_drawn() {
    let mut e = boxes(ParticleSimulation::Gpu);
    e.shape = EmitShape::Box {
        size: Vec3::splat(3.0),
    };
    e.lifetime = Range::constant(DT * 0.5);
    let Some(mut rig) = rig(e) else {
        return;
    };
    rig.emit_at(Vec3::ZERO, 70);
    rig.edit(|e| e.lifetime = Range::constant(1000.0));
    rig.emit_at(Vec3::ZERO, 90);
    rig.tick();
    rig.render();
    assert_eq!(rig.args(), [36, 90], "a box each for the live");
    let sorted = |rig: &super::Rig| {
        let e = &rig.r.particle_renderer.gpu.emitters[&rig.key()];
        e.sort.as_ref().map(|s| read::<[u32; 2]>(&rig.r, &s.order))
    };
    assert_eq!(sorted(&rig), None, "an opaque one records no sort");
    rig.glass();
    rig.tick();
    rig.render();
    assert_eq!(rig.args(), [36, 90]);
    let order = sorted(&rig).expect("a glass one draws by the sort");
    let particles = rig.particles();
    let z: Vec<f32> = order[..90]
        .iter()
        .map(|pair| particles[pair[1] as usize].position[2])
        .collect();
    assert!(
        z.windows(2).all(|w| w[1] > w[0] - 0.01),
        "back to front: {z:?}"
    );
    rig.edit(|e| e.render.material = None);
    rig.tick();
    rig.render();
    assert_eq!(sorted(&rig), None, "and lets it go");
    rig.edit(|e| e.render.mode = ParticleRenderMode::Billboard);
    rig.tick();
    rig.render();
    let gpu = &rig.r.particle_renderer.gpu;
    assert!(gpu.solid_draw(rig.key()).is_none(), "sprites hold no list");
}

#[test]
fn gpu_an_emitter_with_no_mesh_or_no_particle_draws_nothing() {
    let Some(mut rig) = rig(boxes(ParticleSimulation::Gpu)) else {
        return;
    };
    rig.edit(|e| e.ensure_initialized());
    rig.render();
    assert_eq!(rig.drawn(), 0, "none born");
    rig.emit_at(Vec3::ZERO, 1);
    rig.tick();
    rig.render();
    assert_eq!((rig.drawn(), rig.args()), (1, [36, 1]));
    rig.edit(|e| e.render.mesh = None);
    rig.tick();
    rig.render();
    assert_eq!(rig.drawn(), 0, "no mesh, no sprite in its place");
}

/// One particle more than a workgroup, and enough for many.
#[test]
fn gpu_every_live_slot_is_listed_once() {
    for count in [65, 5000] {
        let mut e = boxes(ParticleSimulation::Gpu);
        e.max_particles = count;
        let Some(mut rig) = rig(e) else {
            return;
        };
        rig.emit_at(Vec3::ZERO, count);
        rig.tick();
        rig.render();
        assert_eq!(rig.args(), [36, count]);
        let e = &rig.r.particle_renderer.gpu.emitters[&rig.key()];
        let solid = e.solid.as_ref().expect("a mesh emitter");
        let listed: Vec<[u32; 2]> = read(&rig.r, &solid.slots);
        let mut slots: Vec<u32> = listed[..count as usize].iter().map(|p| p[1]).collect();
        slots.sort_unstable();
        assert!(slots.iter().copied().eq(0..count), "{count}");
    }
}
