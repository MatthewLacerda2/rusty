//! The Image inspector card: tint, texture, image type and the per-type
//! fields (9-slice border, fill, preserve aspect), the raycast target, and the
//! look: gradient tint, shadow, glow and blend mode. Widgets
//! edit a snapshot; every write routes through `edit::authoring::ui::image`.

use crate::inspector::components::card::remove_component;
use egui_phosphor::regular as icon;
use rusty_edit::authoring::ComponentKind;

use super::look::{blend_row, effects_rows, gradient_editor};
use super::{combo, vec4_row};
use crate::inspector::components::card::component_card;
use rusty_asset::MapRef;
use rusty_components::{FillMethod, FillOrigin, ImageComponent, ImageType};
use rusty_edit::authoring::ui::image as image_ops;

/// Image card. A THIN client: widgets edit a snapshot and the changed
/// snapshot is written back field by field through the shared ops; remove detaches.
pub fn draw(ui: &mut egui::Ui, world: &mut rusty_ecs::World, id: u32) {
    let Some(mut edit) = world.image(id).map(|i| i.clone()) else {
        return;
    };
    let mut remove = false;
    let mut changed = false;
    component_card(ui, icon::IMAGE, "Image", Some(&mut remove), |ui| {
        changed |= draw_common(ui, &mut edit);
        changed |= match edit.image_type {
            ImageType::Simple => ui
                .checkbox(&mut edit.preserve_aspect, "Preserve Aspect")
                .changed(),
            ImageType::Sliced => vec4_row(ui, "Border:", edit.border)
                .map(|b| edit.border = b)
                .is_some(),
            ImageType::Tiled => false,
            ImageType::Filled => draw_fill(ui, &mut edit),
        };
        changed |= ui
            .checkbox(&mut edit.raycast_target, "Raycast Target")
            .changed();
        changed |= gradient_editor(ui, &mut edit.gradient);
        changed |= effects_rows(ui, &mut edit.shadow, &mut edit.glow);
        changed |= blend_row(ui, &mut edit.blend);
        changed |= super::shader::row(ui, &mut edit.shader);
    });
    if changed {
        if let Some(mut i) = world.image_mut(id) {
            write_back(&mut i, edit);
        }
    }
    if remove {
        remove_component(world, id, ComponentKind::Image);
    }
}

/// Colour, texture path and image type.
fn draw_common(ui: &mut egui::Ui, edit: &mut ImageComponent) -> bool {
    let mut color = edit.color.to_array();
    let mut changed = ui
        .horizontal(|ui| {
            ui.label("Color:");
            ui.color_edit_button_rgba_unmultiplied(&mut color).changed()
        })
        .inner;
    edit.color = glam::Vec4::from_array(color);
    let mut path = edit
        .texture
        .as_ref()
        .map(MapRef::to_string)
        .unwrap_or_default();
    changed |= ui
        .horizontal(|ui| {
            ui.label("Texture:");
            ui.text_edit_singleline(&mut path).changed()
        })
        .inner;
    edit.texture = Some(path.into());
    let types = ImageType::ALL;
    changed |= combo(ui, "Image Type", &mut edit.image_type, &types, |t| t.name());
    changed
}

/// Fill method, origin, amount and direction.
fn draw_fill(ui: &mut egui::Ui, edit: &mut ImageComponent) -> bool {
    let methods = FillMethod::ALL;
    let origins = FillOrigin::ALL;
    let mut changed = combo(ui, "Fill Method", &mut edit.fill_method, &methods, |m| {
        m.name()
    });
    changed |= combo(ui, "Fill Origin", &mut edit.fill_origin, &origins, |o| {
        o.name()
    });
    changed |= ui
        .horizontal(|ui| {
            ui.label("Fill Amount:");
            ui.add(crate::widgets::slider(&mut edit.fill_amount, 0.0..=1.0))
                .changed()
        })
        .inner;
    if edit.fill_method == FillMethod::Radial360 {
        changed |= ui.checkbox(&mut edit.fill_clockwise, "Clockwise").changed();
    }
    changed
}

/// Write the edited snapshot back through the shared ops (method before origin, so
/// the origin is fitted to the new method).
fn write_back(i: &mut ImageComponent, edit: ImageComponent) {
    image_ops::set_color(i, edit.color);
    image_ops::set_texture(i, edit.texture.as_ref().map(MapRef::to_string));
    image_ops::set_image_type(i, edit.image_type);
    image_ops::set_border(i, edit.border);
    image_ops::set_fill_method(i, edit.fill_method);
    image_ops::set_fill_origin(i, edit.fill_origin);
    image_ops::set_fill_amount(i, edit.fill_amount);
    image_ops::set_fill_clockwise(i, edit.fill_clockwise);
    image_ops::set_preserve_aspect(i, edit.preserve_aspect);
    image_ops::set_raycast_target(i, edit.raycast_target);
    image_ops::set_gradient(i, edit.gradient);
    image_ops::set_shadow(i, edit.shadow.offset, edit.shadow.blur, edit.shadow.color);
    image_ops::set_glow(i, edit.glow.size, edit.glow.intensity, edit.glow.color);
    image_ops::set_blend(i, edit.blend);
    super::shader::write_back(&mut i.shader, edit.shader);
}

impl crate::inspector::components::add::AddEntry for rusty_components::ImageComponent {
    const CATEGORY: crate::inspector::components::add::Category =
        crate::inspector::components::add::Category::Ui;
    const LABEL: &'static str = "Image";
    const ICON: &'static str = egui_phosphor::regular::IMAGE;
}
