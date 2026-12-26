//! How a colliding emitter meets the world: the `Gpu` one's source and the depth's knob.

use super::widgets::{clamped, combo};
use super::{apply, Cx};
use rusty_components::particle::{CollisionSource, DepthCollision};
use rusty_edit::authoring::particles as particle_ops;
use rusty_scene::{CollisionResponse, ParticleEmitterComponent};

pub(super) fn draw(ui: &mut egui::Ui, cx: &mut Cx<'_>, p: &ParticleEmitterComponent) {
    if p.collision == CollisionResponse::None {
        return;
    }
    let mut source = p.collision_source;
    if !p.on_gpu() && source == CollisionSource::Depth {
        return;
    }
    let sources = CollisionSource::ALL.map(|s| (s, s.name()));
    if combo(ui, "Collision Source", &mut source, &sources) {
        apply(cx, |c| particle_ops::set_collision_source(c, source));
    }
    ui.label(note(p.on_gpu(), source));
    if p.on_gpu() && source == CollisionSource::Depth {
        let mut thickness = p.depth_collision.thickness;
        if clamped(ui, "Thickness:", &mut thickness, 0.0..=5.0) {
            apply(cx, |c| {
                particle_ops::set_depth_collision(c, DepthCollision { thickness });
            });
        }
    }
}

fn note(on_gpu: bool, source: CollisionSource) -> &'static str {
    match (on_gpu, source) {
        (false, _) => "A Cpu emitter collides with the physics world: Static changes nothing.",
        (true, CollisionSource::Depth) => "Collides with what the camera sees.",
        (true, CollisionSource::Static) => "Collides with static opaque geometry, seen or not.",
    }
}
