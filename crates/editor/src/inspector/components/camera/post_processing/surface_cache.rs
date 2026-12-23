//! The Surface Cache Global Illumination section: its switch, under SSIL's.

use super::{toggle, Section};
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
    toggle(ui, (world, id), label, on, surface_cache::set_active);
}
