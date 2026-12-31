mod detail;
mod library;
mod maps;
mod shader_params;
mod slots;
mod surface;
#[cfg(test)]
mod tests;

pub(in crate::inspector) use library::apply as apply_action;
pub use library::{MaterialAction, MaterialDelete};

use crate::inspector::components::card::remove_component;
use rusty_edit::authoring::ComponentKind;
use std::collections::BTreeMap;

use egui_phosphor::regular as icon;

use crate::inspector::components::card::component_card;
use crate::inspector::preview::{self, PreviewSubject};
use crate::EditorUi;
use rusty_asset::MapRef;
use rusty_edit::authoring::material::FACTOR_RANGE;
use rusty_edit::authoring::material::{
    self as mat_ops, COORDINATE_FIELDS, FACE_FIELDS, SURFACE_FIELDS,
};
use rusty_scene::{MaterialAsset, RenderMode};

/// The card edits the shared library `MaterialAsset` that `id` references.
pub fn draw_material_card(
    ui: &mut egui::Ui,
    editor: &mut EditorUi,
    world: &mut rusty_ecs::World,
    id: u32,
    materials: &mut BTreeMap<String, MaterialAsset>,
    action: &mut Option<MaterialAction>,
) {
    let Some(first) = world.material(id).map(|m| m.first().to_string()) else {
        return;
    };
    if let Some(pending) = world.take_pending_material(id) {
        mat_ops::fold_pending(materials, &first, pending);
    }
    // A multi-material mesh lists its slots; the card edits the one selected.
    let Some(key) = slots::draw_slots(ui, world, id, materials) else {
        return;
    };
    let defined = materials.contains_key(&key);
    library::draw(ui, &editor.material_delete, &key, defined, action);

    preview::draw_tab_strip(ui, &mut editor.preview_tab_active, editor.theme);
    if editor.preview_tab_active {
        let shown = materials.get(&key).cloned().unwrap_or_default();
        preview::draw(ui, editor, PreviewSubject::Material(Box::new(shown)));
        return;
    }

    let remove = if defined {
        draw_material(ui, materials, &key)
    } else {
        define_if_edited(materials, &key, |shown| draw_material(ui, shown, &key))
    };
    if remove {
        remove_component(world, id, ComponentKind::Texture);
    }
}

/// Showing an undefined name defines nothing: only an edit does.
fn define_if_edited(
    materials: &mut BTreeMap<String, MaterialAsset>,
    key: &str,
    card: impl FnOnce(&mut BTreeMap<String, MaterialAsset>) -> bool,
) -> bool {
    let mut shown = BTreeMap::from([(key.to_string(), MaterialAsset::default())]);
    let remove = card(&mut shown);
    let edited = shown.remove(key).filter(|m| *m != MaterialAsset::default());
    if let Some(edited) = edited {
        mat_ops::fold_pending(materials, key, edited);
    }
    remove
}

/// The card body; `true` if the user clicked its remove button.
fn draw_material(
    ui: &mut egui::Ui,
    materials: &mut BTreeMap<String, MaterialAsset>,
    key: &str,
) -> bool {
    let mut remove = false;
    component_card(ui, icon::PAINT_BRUSH, "Material", Some(&mut remove), |ui| {
        draw_material_factors(ui, materials, key);

        maps::draw(ui, materials, key);
        surface::draw_fields(ui, COORDINATE_FIELDS, materials, key);
        detail::draw(ui, materials, key);

        draw_material_transparency(ui, materials, key);
        surface::draw_fields(ui, FACE_FIELDS, materials, key);
        surface::draw_fields(ui, SURFACE_FIELDS, materials, key);

        // The authored surface shader — `Material.SetShader`'s twin.
        let mut shader = materials[key].shader.clone().unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label("Shader:");
            if ui.text_edit_singleline(&mut shader).changed() {
                mat_ops::set_shader(materials, key, shader);
            }
        })
        .response
        .on_hover_text("An authored surface shader's name; empty = the standard shader");
        shader_params::draw_shader_params(ui, materials, key);
        shader_params::draw_shader_textures(ui, materials, key);
    });
    remove
}

fn draw_material_factors(
    ui: &mut egui::Ui,
    materials: &mut BTreeMap<String, MaterialAsset>,
    key: &str,
) {
    let mut albedo = materials[key]
        .base_color_map
        .as_ref()
        .map(MapRef::to_string)
        .unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label("Albedo Map Path:");
        if ui.text_edit_singleline(&mut albedo).changed() {
            mat_ops::set_base_color_map(materials, key, albedo);
        }
    });

    let mut base_color = materials[key].base_color;
    ui.horizontal(|ui| {
        ui.label("Color Tint:");
        if ui.color_edit_button_rgb(&mut base_color).changed() {
            mat_ops::set_base_color(materials, key, base_color);
        }
    });

    if let Some(metallic) = factor_slider(ui, "Metallic:", materials[key].metallic) {
        mat_ops::set_metallic(materials, key, metallic);
    }

    if let Some(roughness) = factor_slider(ui, "Roughness:", materials[key].roughness) {
        mat_ops::set_roughness(materials, key, roughness);
    }

    let mut emissive = materials[key].emissive;
    ui.horizontal(|ui| {
        ui.label("Emissive:");
        if ui.color_edit_button_rgb(&mut emissive).changed() {
            mat_ops::set_emissive(materials, key, emissive);
        }
    });
}

/// The rendering-mode selector + its mode-specific knob. `Opaque` shows neither
/// `Alpha` nor `Alpha Cutoff`: both would be inert.
fn draw_material_transparency(
    ui: &mut egui::Ui,
    materials: &mut BTreeMap<String, MaterialAsset>,
    key: &str,
) {
    let mut render_mode = materials[key].render_mode;
    ui.horizontal(|ui| {
        ui.label("Rendering Mode:");
        egui::ComboBox::from_id_salt("RenderModeSelector")
            .selected_text(render_mode.name())
            .show_ui(ui, |ui| {
                for mode in RenderMode::ALL {
                    if ui
                        .selectable_value(&mut render_mode, mode, mode.name())
                        .changed()
                    {
                        mat_ops::set_render_mode(materials, key, render_mode);
                    }
                }
            });
    });

    if render_mode == RenderMode::Transparent {
        if let Some(alpha) = factor_slider(ui, "Alpha:", materials[key].alpha) {
            mat_ops::set_alpha(materials, key, alpha);
        }
    }
    if render_mode == RenderMode::Cutout {
        if let Some(cutoff) = factor_slider(ui, "Alpha Cutoff:", materials[key].alpha_cutoff) {
            mat_ops::set_alpha_cutoff(materials, key, cutoff);
        }
    }
}

/// A labelled slider over [`FACTOR_RANGE`]; the new value when the user moved it.
fn factor_slider(ui: &mut egui::Ui, label: &str, mut value: f32) -> Option<f32> {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(crate::widgets::slider(&mut value, FACTOR_RANGE))
            .changed()
    })
    .inner
    .then_some(value)
}

impl crate::inspector::components::add::AddEntry for rusty_components::MaterialComponent {
    const CATEGORY: crate::inspector::components::add::Category =
        crate::inspector::components::add::Category::Rendering;
    const LABEL: &'static str = "Material / Texture Component";
}
