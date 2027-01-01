use crate::widgets::edit_rgb;
use crate::widgets::DragRange;
use egui_phosphor::regular as icon;

mod fov;
mod motion_blur;
mod occlusion;
pub(crate) mod post_processing;
mod taa;
mod target;

pub use post_processing::{commit_abandoned_paths, draw_post_processing};

use crate::inspector::components::card::component_card;
use rusty_edit::authoring::{self, rendering::camera as camera_ops, ComponentKind};
use rusty_scene::{CameraComponent, ClearFlags};

pub fn draw_camera(
    ui: &mut egui::Ui,
    world: &mut rusty_ecs::World,
    id: u32,
    named_layers: &[(u8, String)],
    view_aspect: f32,
) {
    let Some(cam) = world.camera(id).map(|c| c.clone()) else {
        return;
    };
    let mut remove = false;
    component_card(ui, icon::VIDEO_CAMERA, "Camera", Some(&mut remove), |ui| {
        target::draw_projection_mode(ui, world, id, &cam);
        draw_projection(ui, world, id, &cam, view_aspect);
        draw_culling_mask(ui, world, id, cam.culling_mask, named_layers);
        occlusion::draw_occlusion_culling(ui, world, id, &cam);
        draw_stacking(ui, world, id, &cam);
        for section in camera_effects() {
            ui.push_id(section.effect, |ui| (section.draw)(ui, world, id, &cam));
        }
        target::draw_target(ui, world, id, &cam);
    });
    if remove {
        authoring::remove_with_cascade(world, id, ComponentKind::Camera);
    }
}

pub(crate) struct CameraSection {
    /// The effect, as `render::postfx::effects` names it.
    pub effect: &'static str,
    /// Where it sits among the camera effects: lower first.
    pub order: u16,
    pub draw: fn(&mut egui::Ui, &mut rusty_ecs::World, u32, &CameraComponent),
}

/// Every effect either card draws a section for, which
/// `render::postfx::completeness` checks against the renderer. A test hook: the
/// root crate's `tests/post_effect_layers.rs` calls it.
#[doc(hidden)]
pub fn drawn_effects() -> Vec<&'static str> {
    let volume = post_processing::SECTIONS.iter().map(|s| s.effect);
    volume
        .chain(CAMERA_SECTIONS.iter().map(|s| s.effect))
        .collect()
}

/// The camera effects' sections, by effect.
pub(crate) const CAMERA_SECTIONS: &[CameraSection] = &[
    // sorted: one row per camera effect; the card orders them by `order`
    CameraSection {
        effect: "fxaa",
        order: 2,
        draw: draw_fxaa,
    },
    CameraSection {
        effect: "motion_blur",
        order: 1,
        draw: motion_blur::draw_motion_blur,
    },
    CameraSection {
        effect: "taa",
        order: 3,
        draw: taa::draw_taa,
    },
];

/// [`CAMERA_SECTIONS`] in the card's order.
fn camera_effects() -> Vec<&'static CameraSection> {
    let mut sections: Vec<&CameraSection> = CAMERA_SECTIONS.iter().collect();
    sections.sort_by_key(|s| s.order);
    sections
}

fn draw_fxaa(ui: &mut egui::Ui, world: &mut rusty_ecs::World, id: u32, cam: &CameraComponent) {
    let mut on = cam.fxaa_active;
    if ui.checkbox(&mut on, "FXAA (Anti-Aliasing)").changed() {
        if let Some(mut c) = world.camera_mut(id) {
            camera_ops::set_fxaa_active(&mut c, on);
        }
    }
}

fn draw_projection(
    ui: &mut egui::Ui,
    world: &mut rusty_ecs::World,
    id: u32,
    cam: &rusty_scene::CameraComponent,
    view_aspect: f32,
) {
    fov::draw_fov(ui, world, id, cam, fov::aspect(cam, view_aspect));
    let mut near = cam.near;
    ui.horizontal(|ui| {
        ui.label("Near Clip:");
        if ui
            .add(
                egui::DragValue::new(&mut near)
                    .speed(0.01)
                    .ranged(0.01..=10.0),
            )
            .changed()
        {
            if let Some(mut c) = world.camera_mut(id) {
                camera_ops::set_near(&mut c, near);
            }
        }
    });
    let mut far = cam.far;
    ui.horizontal(|ui| {
        ui.label("Far Clip:");
        if ui
            .add(
                egui::DragValue::new(&mut far)
                    .speed(1.0)
                    .ranged(1.0..=1000.0),
            )
            .changed()
        {
            if let Some(mut c) = world.camera_mut(id) {
                camera_ops::set_far(&mut c, far);
            }
        }
    });
}

/// The Unity-style culling-mask checklist: one checkbox per offered layer, plus
/// Everything/Nothing shortcuts. Each toggle computes the next mask from the
/// snapshot `mask`.
fn draw_culling_mask(
    ui: &mut egui::Ui,
    world: &mut rusty_ecs::World,
    id: u32,
    mask: u32,
    named_layers: &[(u8, String)],
) {
    ui.add_space(3.0);
    ui.label("Culling Mask");
    ui.horizontal(|ui| {
        if ui.small_button("Everything").clicked() && mask != u32::MAX {
            if let Some(mut c) = world.camera_mut(id) {
                camera_ops::set_culling_mask(&mut c, u32::MAX);
            }
        }
        if ui.small_button("Nothing").clicked() && mask != 0 {
            if let Some(mut c) = world.camera_mut(id) {
                camera_ops::set_culling_mask(&mut c, 0);
            }
        }
    });
    for (index, label) in named_layers {
        let bit = 1u32 << *index;
        let mut on = mask & bit != 0;
        if ui.checkbox(&mut on, label).changed() {
            let next = if on { mask | bit } else { mask & !bit };
            if let Some(mut c) = world.camera_mut(id) {
                camera_ops::set_culling_mask(&mut c, next);
            }
        }
    }
}

fn draw_stacking(ui: &mut egui::Ui, world: &mut rusty_ecs::World, id: u32, cam: &CameraComponent) {
    let mut render_order = cam.render_order;
    ui.add_space(3.0);
    ui.horizontal(|ui| {
        ui.label("Render Order (Depth):");
        if ui
            .add(egui::DragValue::new(&mut render_order).speed(1))
            .changed()
        {
            if let Some(mut c) = world.camera_mut(id) {
                camera_ops::set_render_order(&mut c, render_order);
            }
        }
    });
    let mut clear_flags = cam.clear_flags;
    ui.horizontal(|ui| {
        ui.label("Clear Flags:");
        egui::ComboBox::from_id_salt("clear_flags")
            .selected_text(clear_flags.name())
            .show_ui(ui, |ui| {
                for value in ClearFlags::ALL {
                    if ui
                        .selectable_value(&mut clear_flags, value, value.name())
                        .changed()
                    {
                        if let Some(mut c) = world.camera_mut(id) {
                            camera_ops::set_clear_flags(&mut c, clear_flags);
                        }
                    }
                }
            });
    });
    if cam.clear_flags == ClearFlags::SolidColor {
        draw_background_color(ui, world, id, cam.background_color);
    }
}

/// Linear RGB, as stored: the picker edits it a channel at a time, clamped to 0..=1 (the API
/// takes HDR above that).
fn draw_background_color(
    ui: &mut egui::Ui,
    world: &mut rusty_ecs::World,
    id: u32,
    color: [f32; 3],
) {
    let mut rgb = color;
    ui.horizontal(|ui| {
        ui.label("Background:");
        if edit_rgb(ui, &mut rgb) {
            if let Some(mut c) = world.camera_mut(id) {
                camera_ops::set_background_color(&mut c, rgb);
            }
        }
    });
}

impl crate::inspector::components::add::AddEntry for rusty_components::CameraComponent {
    const CATEGORY: crate::inspector::components::add::Category =
        crate::inspector::components::add::Category::Rendering;
    const LABEL: &'static str = "Camera Component";
}
