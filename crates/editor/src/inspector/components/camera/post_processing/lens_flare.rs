//! The Lens Flare section: its switch and, while on, its strengths, the
//! ghost count, the tint and the flare's chromatic aberration.

use super::{knob, knob_row, toggle, Section};
use crate::widgets::edit_rgb;
use rusty_components::rendering::post_processing::LensFlare;
use rusty_edit::authoring::rendering::post_processing::lens_flare;
use rusty_scene::PostProcessingComponent;

pub(super) const SECTION: Section = Section {
    effect: "lens_flare",
    group: None,
    order: 11,
    draw,
};

fn draw(ui: &mut egui::Ui, world: &mut rusty_ecs::World, id: u32, vc: &PostProcessingComponent) {
    let on = vc.lens_flare.active;
    toggle(
        ui,
        (&mut *world, id),
        "  Lens Flare",
        on,
        lens_flare::set_active,
    );
    if !on {
        return;
    }
    ghost_count(ui, (&mut *world, id), vc);
    let knobs = lens_flare::EFFECT.knobs;
    let rows = [
        ("    Intensity:", "intensity", 5.0),
        ("    Ghost Intensity:", "ghost_intensity", 5.0),
        ("    Halo Intensity:", "halo_intensity", 5.0),
        ("    Streak Intensity:", "streak_intensity", 5.0),
        ("    Chromatic Aberration:", "chromatic_aberration", 1.0),
    ];
    for (label, field, max) in rows {
        let row = (label, knob(knobs, field));
        knob_row(ui, (&mut *world, id), row, vc, 0.0..=max);
    }
    tint(ui, (world, id), vc);
}

/// The ghost count's slider, a whole number.
fn ghost_count(
    ui: &mut egui::Ui,
    (world, id): (&mut rusty_ecs::World, u32),
    vc: &PostProcessingComponent,
) {
    let mut count = vc.lens_flare.ghost_count;
    let changed = ui
        .horizontal(|ui| {
            ui.label("    Ghosts:");
            let range = 0..=LensFlare::MAX_GHOSTS;
            ui.add(crate::widgets::slider(&mut count, range)).changed()
        })
        .inner;
    if changed {
        if let Some(mut c) = world.post_processing_mut(id) {
            lens_flare::set_ghost_count(&mut c, count);
        }
    }
}

/// The tint's colour button.
fn tint(
    ui: &mut egui::Ui,
    (world, id): (&mut rusty_ecs::World, u32),
    vc: &PostProcessingComponent,
) {
    let mut tint = vc.lens_flare.tint;
    let changed = ui
        .horizontal(|ui| {
            ui.label("    Tint:");
            edit_rgb(ui, &mut tint)
        })
        .inner;
    if changed {
        if let Some(mut c) = world.post_processing_mut(id) {
            lens_flare::set_tint(&mut c, tint);
        }
    }
}
