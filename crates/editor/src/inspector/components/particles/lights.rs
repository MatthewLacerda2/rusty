use super::widgets::{clamped, drag_u32};
use super::{apply, Cx};
use rusty_components::particle::PARTICLE_LIGHTS_MAX;
use rusty_components::ParticleEmitterComponent;
use rusty_edit::authoring::particles as particle_ops;

/// The *Lights* module: which particles carry a point light, and how bright.
pub(super) fn draw(ui: &mut egui::Ui, cx: &mut Cx<'_>, p: &ParticleEmitterComponent) {
    let mut l = p.lights;
    let mut changed = ui.checkbox(&mut l.enabled, "Lights").changed();
    if l.enabled {
        changed |= clamped(ui, "Light Ratio:", &mut l.ratio, 0.0..=1.0);
        changed |= drag_u32(
            ui,
            "Max Lights:",
            &mut l.max_lights,
            0..=PARTICLE_LIGHTS_MAX,
        );
        changed |= clamped(ui, "Light Intensity:", &mut l.intensity, 0.0..=100.0);
        changed |= clamped(ui, "Light Range:", &mut l.range, 0.0..=200.0);
    }
    if changed {
        apply(cx, |e| particle_ops::set_lights(e, l));
    }
    for line in particle_ops::gpu_warnings(p) {
        if line.starts_with("particle lights") {
            ui.colored_label(ui.visuals().warn_fg_color, line);
        }
    }
}
