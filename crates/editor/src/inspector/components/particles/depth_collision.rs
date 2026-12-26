//! The depth collision's knob, shown where it does something: a colliding `Gpu` emitter.

use super::widgets::clamped;
use super::{apply, Cx};
use rusty_components::particle::DepthCollision;
use rusty_edit::authoring::particles as particle_ops;
use rusty_scene::{CollisionResponse, ParticleEmitterComponent};

pub(super) fn draw(ui: &mut egui::Ui, cx: &mut Cx<'_>, p: &ParticleEmitterComponent) {
    if !p.on_gpu() || p.collision == CollisionResponse::None {
        return;
    }
    ui.label("Collides with what the camera sees.");
    let mut thickness = p.depth_collision.thickness;
    if clamped(ui, "Thickness:", &mut thickness, 0.0..=5.0) {
        apply(cx, |c| {
            particle_ops::set_depth_collision(c, DepthCollision { thickness });
        });
    }
}
