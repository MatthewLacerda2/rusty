use crate::inspector::components::card::remove_component;
use crate::widgets::DragRange;
use egui_phosphor::regular as icon;
use rusty_edit::authoring::ComponentKind;

use crate::inspector::components::card::component_card;
use crate::inspector::components::render::pick;
use rusty_components::{LodFadeMode, LodGroupComponent, LodLevel};
use rusty_ecs::World;
use rusty_edit::authoring::rendering::lod_group as lod_ops;

/// Route one edit through the shared ops.
fn write(world: &mut World, id: u32, op: impl FnOnce(&mut LodGroupComponent)) {
    if let Some(mut g) = world.lod_group_mut(id) {
        op(&mut g);
    }
}

pub fn draw_lod_group(ui: &mut egui::Ui, world: &mut World, id: u32) {
    let Some(g) = world.lod_group(id).map(|g| g.clone()) else {
        return;
    };
    let mut remove = false;
    component_card(
        ui,
        icon::STACK_SIMPLE,
        "LOD Group",
        Some(&mut remove),
        |ui| {
            let mut size = g.size;
            let drag = egui::DragValue::new(&mut size)
                .speed(0.05)
                .ranged(lod_ops::MIN_SIZE..=f32::MAX);
            if ui
                .horizontal(|ui| {
                    ui.label("Size (m):");
                    ui.add(drag).changed()
                })
                .inner
            {
                write(world, id, |c| lod_ops::set_size(c, size));
            }
            let salt = ("lod_fade_mode", id);
            if let Some(mode) = pick(ui, salt, "Fade Mode:", g.fade_mode, LodFadeMode::ALL) {
                write(world, id, |c| lod_ops::set_fade_mode(c, mode));
            }
            for (i, level) in g.levels.iter().enumerate() {
                ui.separator();
                if draw_level(ui, world, id, i, level) && g.fade_mode != LodFadeMode::None {
                    draw_fade_width(ui, world, id, i, level.fade_width);
                }
            }
            ui.separator();
            if ui.button(format!("{}  Add Level", icon::PLUS)).clicked() {
                write(world, id, |c| {
                    lod_ops::add_level(c);
                });
            }
        },
    );
    if remove {
        remove_component(world, id, ComponentKind::LodGroup);
    }
}

fn draw_fade_width(ui: &mut egui::Ui, world: &mut World, id: u32, i: usize, width: f32) {
    let mut width = width;
    let slider = egui::Slider::new(&mut width, 0.0..=1.0);
    let row = ui.horizontal(|ui| {
        ui.label("  Fade Transition Width:");
        ui.add(slider).changed()
    });
    if row.inner {
        write(world, id, |c| lod_ops::set_level_fade_width(c, i, width));
    }
}

/// One level: threshold, renderers, and its remove button. False once it is removed.
fn draw_level(ui: &mut egui::Ui, world: &mut World, id: u32, i: usize, level: &LodLevel) -> bool {
    let mut percent = level.screen_height * 100.0;
    let (changed, drop_level) = ui
        .horizontal(|ui| {
            ui.strong(format!("LOD{i}"));
            ui.label("down to");
            let drag = egui::DragValue::new(&mut percent)
                .speed(0.1)
                .suffix(" %")
                .ranged(0.0..=100.0);
            let changed = ui.add(drag).changed();
            (changed, ui.small_button(icon::TRASH).clicked())
        })
        .inner;
    if changed {
        let h = percent / 100.0;
        write(world, id, |c| lod_ops::set_level_height(c, i, h));
    }
    if drop_level {
        write(world, id, |c| lod_ops::remove_level(c, i));
        return false;
    }
    let mut renderers = level.renderers.clone();
    let mut edited = false;
    renderers.retain(|&r| {
        let name = world.name(r).map_or("<missing>".to_string(), |n| n.clone());
        let keep = !ui
            .horizontal(|ui| {
                ui.label(format!("  {name} (#{r})"));
                ui.small_button(icon::X).clicked()
            })
            .inner;
        edited |= !keep;
        keep
    });
    edited |= add_renderer_row(ui, i, &mut renderers);
    if edited {
        write(world, id, |c| lod_ops::set_renderers(c, i, renderers));
    }
    true
}

/// An entity-id field and a button that appends it to `renderers`. The id being
/// typed lives in egui's temp memory, per level. Returns whether one was added.
fn add_renderer_row(ui: &mut egui::Ui, level: usize, renderers: &mut Vec<u32>) -> bool {
    let key = ui.id().with(("lod_add_renderer", level));
    let mut next: u32 = ui.data_mut(|d| d.get_temp(key).unwrap_or(0));
    let added = ui
        .horizontal(|ui| {
            ui.label("  Add renderer id:");
            ui.add(egui::DragValue::new(&mut next));
            ui.small_button(icon::PLUS).clicked()
        })
        .inner;
    ui.data_mut(|d| d.insert_temp(key, next));
    if added && !renderers.contains(&next) {
        renderers.push(next);
        return true;
    }
    false
}

impl crate::inspector::components::add::AddEntry for rusty_components::LodGroupComponent {
    const CATEGORY: crate::inspector::components::add::Category =
        crate::inspector::components::add::Category::Rendering;
    const LABEL: &'static str = "LOD Group";
    const ICON: &'static str = egui_phosphor::regular::STACK_SIMPLE;
}
