//! The ring and the last amount through what a particle meets.

use super::{dust, rig};
use rusty_components::particle::{EmitShape, ParticleSimulation, SimulationSpace};
use rusty_core::curve::Range;

#[test]
fn gpu_the_ring_holds_its_cap_and_a_density_of_zero_none() {
    let mut few = dust(1.0);
    few.max_particles = 100;
    let Some(mut r) = rig("ring", few) else {
        return;
    };
    r.frame(0.0);
    r.frame(0.5);
    r.frame(1.0);
    assert_eq!(r.count(), 100, "the oldest are overwritten");
    r.edit(|e| {
        e.clear_particles();
        e.shape = EmitShape::Dissolve { density: 0.0 };
    });
    r.frame(0.0);
    r.frame(1.0);
    assert_eq!(r.count(), 0, "a density of 0");
    r.edit(|e| {
        e.shape = EmitShape::Dissolve { density: 1.0 };
        e.max_particles = 0;
    });
    r.frame(0.0);
    r.frame(1.0);
    assert_eq!(r.count(), 0, "no room");
}

#[test]
fn gpu_flakes_die_and_their_slots_cost_nothing_after() {
    let mut brief = dust(1.0);
    brief.lifetime = Range::constant(0.1);
    let Some(mut r) = rig("brief", brief) else {
        return;
    };
    r.frame(0.0);
    let key = (r.scene.borrow().id(), r.ball);
    let slots = |r: &super::Rig| {
        let scene = r.scene.borrow();
        let e = scene.world.particles(r.ball).expect("an emitter");
        r.r.particle_renderer.gpu.emitters[&key].slots(&e.runtime.gpu)
    };
    assert_eq!(slots(&r), 0, "nothing to step or draw yet");
    r.frame(0.5);
    assert!(r.count() > 100 && slots(&r) == 20_000);
    // Longer than they live with no frame drawn: no step reaches them.
    (0..30).for_each(|_| r.tick());
    r.frame(0.5);
    assert_eq!((r.count(), slots(&r)), (0, 0), "all dead");
}

#[test]
fn gpu_play_a_clear_and_an_inactive_body_start_over() {
    let Some(mut r) = rig("over", dust(1.0)) else {
        return;
    };
    r.frame(0.0);
    r.frame(0.1);
    assert!(r.count() > 0);
    r.edit(|e| e.runtime = Default::default());
    r.render();
    assert_eq!(r.count(), 0, "out of Play nothing is kept");
    r.frame(0.2);
    assert_eq!(r.count(), 0, "Play's first frame has no last amount");
    r.frame(0.28);
    let some = r.count();
    assert!(some > 0);
    let active = |r: &super::Rig, on| r.scene.borrow_mut().world.set_active(r.ball, on);
    active(&r, false);
    r.render();
    active(&r, true);
    r.frame(0.34);
    assert_eq!(
        r.count(),
        some,
        "what went while it was inactive is not shed"
    );
    r.edit(|e| e.active = false);
    r.frame(0.4);
    r.edit(|e| e.active = true);
    r.frame(0.4);
    assert_eq!(r.count(), some, "nor while its emission was off");
    r.frame(0.46);
    assert!(r.count() > some, "and it goes on");
}

#[test]
fn gpu_a_cpu_emitter_and_an_undissolved_shape_shed_nothing() {
    let Some(mut r) = rig("other", dust(1.0)) else {
        return;
    };
    r.edit(|e| e.simulation = ParticleSimulation::Cpu);
    r.frame(0.0);
    r.frame(1.0);
    assert_eq!(r.count(), 0);
    r.edit(|e| (e.simulation, e.shape) = (ParticleSimulation::Gpu, EmitShape::Point));
    r.frame(0.0);
    r.frame(1.0);
    assert_eq!(r.count(), 0);
}

#[test]
fn gpu_an_origin_shift_and_a_local_emitter_keep_flakes_on_the_body() {
    for space in [SimulationSpace::World, SimulationSpace::Local] {
        let mut e = dust(1.0);
        e.simulation_space = space;
        let Some(mut r) = rig("shift", e) else {
            return;
        };
        r.frame(0.0);
        r.frame(0.4);
        let by = r.scene.borrow_mut().shift_origin(glam::IVec3::new(1, 0, 0));
        r.camera.position += by;
        // No tick since the shift: these births meet particles yet to take it.
        super::dissolve(&r.scene, r.ball, &r.look, 0.8);
        r.render();
        r.frame(0.8);
        let key = (r.scene.borrow().id(), r.ball);
        let frame = r.r.particle_renderer.gpu.emitters[&key].emitter.frame;
        let frame = glam::Mat4::from_cols_array(&frame);
        let flakes = r.living();
        assert!(flakes.len() > 500, "{space:?}: {}", flakes.len());
        for p in flakes {
            let at = frame.transform_point3(p.position.into()) - by;
            // A float's step at the shift's 1 km or so.
            assert!((at.length() - 1.0).abs() < 0.05, "{space:?}: {at}, by {by}");
        }
    }
}
