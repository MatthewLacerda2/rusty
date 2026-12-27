//! A floating-origin shift, with flakes alive and with none.

use glam::Vec3;

use super::{dust, rig, Rig};
use rusty_components::particle::SimulationSpace;

fn shift(r: &mut Rig) -> Vec3 {
    let by = (r.scene.borrow_mut()).shift_origin(glam::IVec3::new(1, 0, 0));
    r.camera.position += by;
    by
}

fn on_the_ball(r: &Rig, by: Vec3, what: &str) {
    let key = (r.scene.borrow().id(), r.ball);
    let frame = r.r.particle_renderer.gpu.emitters[&key].emitter.frame;
    let frame = glam::Mat4::from_cols_array(&frame);
    let flakes = r.living();
    assert!(flakes.len() > 500, "{what}: {}", flakes.len());
    for p in flakes {
        let at = frame.transform_point3(p.position.into()) - by;
        // A float's step at the shift's 1 km or so.
        assert!((at.length() - 1.0).abs() < 0.05, "{what}: {at}, by {by}");
    }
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
        let by = shift(&mut r);
        // No tick since the shift: these births meet particles yet to take it.
        super::dissolve(&r.scene, r.ball, &r.look, 0.8);
        r.render();
        r.frame(0.8);
        on_the_ball(&r, by, &format!("{space:?}"));
    }
}

#[test]
fn gpu_the_first_flakes_after_an_origin_shift_are_born_on_the_body() {
    let Some(mut r) = rig("shift_whole", dust(1.0)) else {
        return;
    };
    r.frame(0.0);
    let by = shift(&mut r);
    r.frame(0.5);
    on_the_ball(&r, by, "as they are first drawn");
    r.frame(0.5);
    on_the_ball(&r, by, "a step later");
}
