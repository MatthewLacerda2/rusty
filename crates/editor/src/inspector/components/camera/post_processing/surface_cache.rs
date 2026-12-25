//! The Surface Cache Global Illumination section: its switch and, while on, its
//! intensity, under SSIL's.

use super::{knob, knob_row, toggle, Section};
use rusty_components::SurfaceCache;
use rusty_edit::authoring::rendering::post_processing::surface_cache;
use rusty_scene::PostProcessingComponent;

pub(super) const SECTION: Section = Section {
    effect: "surface_cache",
    group: None,
    order: 54,
    draw,
};

fn draw(ui: &mut egui::Ui, world: &mut rusty_ecs::World, id: u32, vc: &PostProcessingComponent) {
    ui.add_space(3.0);
    ui.label("Surface Cache Global Illumination");
    let on = vc.surface_cache.active;
    let label = "  Surface Cache Active";
    toggle(ui, (&mut *world, id), label, on, surface_cache::set_active);
    if on {
        let knob = knob(surface_cache::EFFECT.knobs, "intensity");
        let range = 0.0..=SurfaceCache::MAX_INTENSITY;
        knob_row(ui, (world, id), ("    Intensity:", knob), vc, range);
    }
}
