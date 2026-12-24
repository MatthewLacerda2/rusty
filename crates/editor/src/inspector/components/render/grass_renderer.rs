use std::ops::RangeInclusive;

use egui_phosphor::regular as icon;

use super::pick;
use crate::inspector::components::card::{component_card, remove_component};
use crate::widgets::{slider, DragRange};
use rusty_asset::MapRef;
use rusty_components::rendering::grass_renderer::{
    MAX_DENSITY, MAX_DRAW_DISTANCE, MAX_SLOPE, SIZE_RANGE,
};
use rusty_components::{GrassMask, GrassRendererComponent as Grass};
use rusty_ecs::World;
use rusty_edit::authoring::rendering::grass_renderer as ops;
use rusty_edit::authoring::ComponentKind;

/// Route one edit through the shared ops.
fn write(world: &mut World, id: u32, op: impl FnOnce(&mut Grass)) {
    if let Some(mut g) = world.grass_renderer_mut(id) {
        op(&mut g);
    }
}

pub fn draw_grass_renderer(ui: &mut egui::Ui, world: &mut World, id: u32) {
    let Some(g) = world.grass_renderer(id).map(|g| g.clone()) else {
        return;
    };
    let mut remove = false;
    component_card(ui, icon::PLANT, "Grass Renderer", Some(&mut remove), |ui| {
        if let Some(mesh) = text_row(ui, "Mesh:", g.mesh.as_deref()) {
            write(world, id, |g| ops::set_mesh(g, &mesh));
        }
        if let Some(material) = text_row(ui, "Material:", g.material.as_deref()) {
            write(world, id, |g| ops::set_material(g, &material));
        }
        draw_numbers(ui, world, id, &g);
        draw_mask(ui, world, id, &g);
        let mut cast = g.cast_shadows;
        if ui.checkbox(&mut cast, "Cast Shadows").changed() {
            write(world, id, |g| ops::set_cast_shadows(g, cast));
        }
    });
    if remove {
        remove_component(world, id, ComponentKind::GrassRenderer);
    }
}

type Row = (&'static str, f32, RangeInclusive<f32>, fn(&mut Grass, f32));

fn draw_numbers(ui: &mut egui::Ui, world: &mut World, id: u32, g: &Grass) {
    let rows: [Row; 5] = [
        (
            "Density (per m²):",
            g.density,
            0.0..=MAX_DENSITY,
            ops::set_density,
        ),
        ("Size:", g.size, SIZE_RANGE.0..=SIZE_RANGE.1, ops::set_size),
        (
            "Size Variation:",
            g.size_variation,
            0.0..=1.0,
            ops::set_size_variation,
        ),
        (
            "Max Slope (°):",
            g.max_slope,
            0.0..=MAX_SLOPE,
            ops::set_max_slope,
        ),
        (
            "Draw Distance (m):",
            g.draw_distance,
            0.0..=MAX_DRAW_DISTANCE,
            ops::set_draw_distance,
        ),
    ];
    for (label, mut value, range, set) in rows {
        let row = ui.horizontal(|ui| {
            ui.label(label);
            ui.add(slider(&mut value, range)).changed()
        });
        if row.inner {
            write(world, id, |g| set(g, value));
        }
    }
    let mut seed = g.seed;
    let row = ui.horizontal(|ui| {
        ui.label("Seed:");
        ui.add(egui::DragValue::new(&mut seed).ranged(0..=u32::MAX))
            .changed()
    });
    if row.inner {
        write(world, id, |g| ops::set_seed(g, seed));
    }
}

fn draw_mask(ui: &mut egui::Ui, world: &mut World, id: u32, g: &Grass) {
    if let Some(m) = pick(ui, ("grass_mask", id), "Mask:", g.mask, GrassMask::ALL) {
        write(world, id, |g| ops::set_mask(g, m));
    }
    if g.mask == GrassMask::Texture {
        let map = g.mask_map.as_ref().map(MapRef::as_str);
        if let Some(map) = text_row(ui, "Mask Map:", map) {
            write(world, id, |g| ops::set_mask_map(g, &map));
        }
    }
}

/// A labelled single-line text row; `Some(new text)` when edited.
fn text_row(ui: &mut egui::Ui, label: &str, value: Option<&str>) -> Option<String> {
    let mut text = value.unwrap_or_default().to_string();
    let row = ui.horizontal(|ui| {
        ui.label(label);
        ui.text_edit_singleline(&mut text).changed()
    });
    row.inner.then_some(text)
}

impl crate::inspector::components::add::AddEntry for rusty_components::GrassRendererComponent {
    const CATEGORY: crate::inspector::components::add::Category =
        crate::inspector::components::add::Category::Rendering;
    const LABEL: &'static str = "Grass Renderer";
    const ICON: &'static str = egui_phosphor::regular::PLANT;
}
