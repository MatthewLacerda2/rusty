use super::widgets::{clamped, curve_editor, drag_u32, vec3};
use super::{apply, Cx};
use rusty_components::particle::NOISE_MAX_OCTAVES;
use rusty_components::ParticleEmitterComponent;
use rusty_edit::authoring::particles as particle_ops;

/// The *Forces* module: curl noise, force over life, vortex and attraction.
pub(super) fn draw(ui: &mut egui::Ui, cx: &mut Cx<'_>, p: &ParticleEmitterComponent) {
    ui.label("Forces (emitter space)");
    draw_noise(ui, cx, p);
    let mut force = p.forces.force.clone();
    let mut changed = vec3(ui, "Force:", &mut force.acceleration, 0.1);
    if let Some(c) = curve_editor(ui, "Force Over Life", &force.over_life) {
        force.over_life = c;
        changed = true;
    }
    if changed {
        apply(cx, |e| particle_ops::set_force(e, force));
    }
    draw_vortex(ui, cx, p);
    draw_attract(ui, cx, p);
}

fn draw_noise(ui: &mut egui::Ui, cx: &mut Cx<'_>, p: &ParticleEmitterComponent) {
    let mut n = p.forces.noise;
    let mut changed = clamped(ui, "Noise Strength:", &mut n.strength, 0.0..=100.0);
    changed |= clamped(ui, "Noise Frequency:", &mut n.frequency, 0.0..=20.0);
    changed |= clamped(ui, "Noise Scroll Speed:", &mut n.scroll_speed, -20.0..=20.0);
    changed |= drag_u32(ui, "Noise Octaves:", &mut n.octaves, 1..=NOISE_MAX_OCTAVES);
    if changed {
        apply(cx, |e| particle_ops::set_noise(e, n));
    }
}

fn draw_vortex(ui: &mut egui::Ui, cx: &mut Cx<'_>, p: &ParticleEmitterComponent) {
    let mut v = p.forces.vortex;
    let mut changed = clamped(ui, "Vortex Strength:", &mut v.strength, -100.0..=100.0);
    changed |= clamped(ui, "Vortex Pull:", &mut v.pull, -100.0..=100.0);
    changed |= vec3(ui, "Vortex Axis:", &mut v.axis, 0.05);
    if changed {
        apply(cx, |e| particle_ops::set_vortex(e, v));
    }
}

fn draw_attract(ui: &mut egui::Ui, cx: &mut Cx<'_>, p: &ParticleEmitterComponent) {
    let mut a = p.forces.attract;
    let mut changed = clamped(ui, "Attract Strength:", &mut a.strength, -100.0..=100.0);
    changed |= vec3(ui, "Attract Point:", &mut a.point, 0.1);
    changed |= clamped(ui, "Attract Radius:", &mut a.radius, 0.0..=100.0);
    if changed {
        apply(cx, |e| particle_ops::set_attract(e, a));
    }
}
