//! What becomes of the kept depth between two frames: a resize and a cut drop it, a change
//! of render scale and a floating-origin shift do not, and a capture does not spend ticks.

use glam::{IVec3, Quat, Vec3};

use super::{falling, rig, Rig};
use crate::{RenderView, OFFSCREEN_FORMAT};
use rusty_components::CollisionResponse::Bounce;
use rusty_core::settings::render_scale::RenderScale;
use rusty_scene::Scene;

const FROM: Vec3 = Vec3::new(0.0, 2.0, 0.0);

/// Just above the floor, falling, with a depth kept.
fn above() -> Option<Rig> {
    let r = rig(falling(Bounce, 0.8), FROM, Quat::IDENTITY)?;
    Some(lowered(r))
}

fn lowered(mut r: Rig) -> Rig {
    r.render();
    while r.particles_height() > 0.5 {
        r.run(1);
    }
    r
}

/// Another of [`above`] on the same renderer.
fn next(r: Rig) -> Rig {
    lowered(r.again(falling(Bounce, 0.8), FROM))
}

impl Rig {
    fn particles_height(&mut self) -> f32 {
        let held = (self.scene.id(), self.id);
        match self.r.particle_renderer.gpu.emitters.contains_key(&held) {
            true => self.particle().1.y,
            false => f32::MAX,
        }
    }

    /// Ticks far enough to reach the floor, drawn in one frame: its height then.
    fn land(&mut self) -> f32 {
        self.tick(12);
        self.render();
        self.particle().1.y
    }
}

#[test]
fn gpu_a_resize_or_a_cut_leaves_one_frame_without_collision() {
    let Some(mut held) = above() else {
        return;
    };
    assert!(held.land() > -0.02, "the control bounces");
    let mut resized = next(held);
    resized.view.resize(&resized.r.device, 96, 128);
    let low = resized.land();
    assert!(low < -0.05, "a resize: no collision, {low}");
    let mut cut = next(resized);
    cut.scene.cameras.cuts.cut(None);
    let low = cut.land();
    assert!(low < -0.05, "a cut: no collision, {low}");
}

#[test]
fn gpu_a_change_of_render_scale_still_collides_by_the_depths_own_size() {
    let Some(mut r) = above() else {
        return;
    };
    let half = RenderScale::new(0.5);
    r.view.set_render_scale(half);
    r.view.resize(&r.r.device, 128, 128);
    assert_eq!(r.view.scene_size().width, 64);
    assert!(r.land() > -0.02);
}

#[test]
fn gpu_an_origin_shift_between_the_frames_still_hits_the_floor_where_it_is() {
    let Some(mut r) = above() else {
        return;
    };
    let by = r.scene.shift_origin(IVec3::new(1, 0, 0));
    assert!(by.x.abs() > 100.0, "the World moved: {by}");
    r.camera.position += by;
    let y = r.land();
    assert!(y > -0.02 && y < 1.0, "it bounced: {y}");
}

#[test]
fn gpu_a_capture_between_two_frames_spends_no_colliding_ticks() {
    let Some(mut r) = above() else {
        return;
    };
    r.tick(12);
    (r.r.render_capture_face(&mut r.view, &r.scene, &r.camera)).send();
    r.render();
    let y = r.particle().1.y;
    assert!(y > -0.02, "{y}");
}

#[test]
fn gpu_a_capture_after_another_scenes_frame_spends_no_colliding_ticks() {
    let Some(mut r) = above() else {
        return;
    };
    // As the editor's Preview tab does: the same renderer draws a scene with no emitter.
    let mut other = RenderView::offscreen(&r.r.device, OFFSCREEN_FORMAT, 64, 64);
    let out = other.color_target_view().expect("a target");
    (r.r).render(&mut other, &Scene::new(), &r.camera, &out, false);
    r.tick(12);
    (r.r.render_capture_face(&mut r.view, &r.scene, &r.camera)).send();
    r.render();
    let y = r.particle().1.y;
    assert!(y > -0.02, "{y}");
}
