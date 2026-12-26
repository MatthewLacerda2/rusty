use super::widgets::clamped;
use super::{apply, Cx};
use crate::inspector::components::ribbons::draw_style;
use rusty_components::ParticleEmitterComponent;
use rusty_edit::authoring::particles as particle_ops;

/// The *Trails* module: the share of particles with one, its life, spacing and style.
pub(super) fn draw(ui: &mut egui::Ui, cx: &mut Cx<'_>, p: &ParticleEmitterComponent) {
    ui.label("Trails");
    let mut t = p.trails.clone();
    let mut changed = clamped(ui, "Trail Ratio:", &mut t.ratio, 0.0..=1.0);
    if t.ratio > 0.0 {
        changed |= clamped(ui, "Trail Time (sec):", &mut t.time, 0.0..=60.0);
        let spacing = &mut t.min_vertex_distance;
        changed |= clamped(ui, "Trail Min Vertex Distance:", spacing, 0.0..=100.0);
        // Its own ids: the Sprite's curves and gradient sit on the same card.
        ui.push_id("trail_style", |ui| {
            if let Some(edit) = draw_style(ui, &t.style) {
                edit.apply(&mut t.style);
                changed = true;
            }
        });
    }
    if changed {
        apply(cx, |e| particle_ops::set_trails(e, t));
    }
}
