use crate::inspector::components::card::{component_card, remove_component};
use crate::inspector::components::particles::widgets::combo;
use crate::widgets::DragRange;
use egui_phosphor::regular as icon;
use rusty_components::{AIPerceptionComponent as Perception, HearingMode};
use rusty_edit::authoring::ai::perception as ops;
use rusty_edit::authoring::ComponentKind;
use std::ops::RangeInclusive;

/// A shared scalar setter, one per drag row.
type Op = fn(&mut Perception, f32);
/// A shared mask setter.
type MaskOp = fn(&mut Perception, u32);

/// Route one edit through the shared ops.
fn write(world: &mut rusty_ecs::World, id: u32, op: impl FnOnce(&mut Perception)) {
    if let Some(mut p) = world.ai_perception_mut(id) {
        op(&mut p);
    }
}

pub fn draw_ai_perception(ui: &mut egui::Ui, world: &mut rusty_ecs::World, id: u32) {
    let Some(p) = world.ai_perception(id).map(|p| p.clone()) else {
        return;
    };
    let mut remove = false;
    component_card(ui, icon::EYE, "AI Perception", Some(&mut remove), |ui| {
        draw_distances(ui, world, id, &p);
        draw_hearing_mode(ui, world, id, &p);
        draw_ages(ui, world, id, &p);
        draw_masks(ui, world, id, &p);
        draw_known(ui, &p);
    });
    if remove {
        remove_component(world, id, ComponentKind::AIPerception);
    }
}

type Row<'a> = (&'a str, f32, RangeInclusive<f32>, Op);

/// The ranges, the cone and the eye height, one drag row each.
fn draw_distances(ui: &mut egui::Ui, world: &mut rusty_ecs::World, id: u32, p: &Perception) {
    let sight: [Row; 5] = [
        (
            "Sight Range:",
            p.sight_range,
            0.0..=500.0,
            ops::set_sight_range,
        ),
        (
            "Lose Sight Range:",
            p.lose_sight_range,
            0.0..=500.0,
            ops::set_lose_sight_range,
        ),
        (
            "Sight Angle (°):",
            p.sight_angle,
            0.0..=ops::MAX_SIGHT_ANGLE,
            ops::set_sight_angle,
        ),
        (
            "Eye Height:",
            p.eye_height,
            -10.0..=10.0,
            ops::set_eye_height,
        ),
        (
            "Hearing Range:",
            p.hearing_range,
            0.0..=500.0,
            ops::set_hearing_range,
        ),
    ];
    drag_rows(ui, world, id, sight);
}

fn draw_hearing_mode(ui: &mut egui::Ui, world: &mut rusty_ecs::World, id: u32, p: &Perception) {
    let mut mode = p.hearing_mode;
    let modes = HearingMode::ALL.map(|m| (m, m.name()));
    if combo(ui, "Hearing Mode", &mut mode, &modes) {
        write(world, id, |p| ops::set_hearing_mode(p, mode));
    }
}

/// The three max ages.
fn draw_ages(ui: &mut egui::Ui, world: &mut rusty_ecs::World, id: u32, p: &Perception) {
    let ages: [Row; 3] = [
        (
            "Sight Max Age (s):",
            p.sight_max_age,
            0.0..=600.0,
            ops::set_sight_max_age,
        ),
        (
            "Hearing Max Age (s):",
            p.hearing_max_age,
            0.0..=600.0,
            ops::set_hearing_max_age,
        ),
        (
            "Damage Max Age (s):",
            p.damage_max_age,
            0.0..=600.0,
            ops::set_damage_max_age,
        ),
    ];
    drag_rows(ui, world, id, ages);
    ui.label("Max age 0: remembered forever");
}

/// Draw `rows`, routing each edit through its setter.
fn drag_rows<const N: usize>(
    ui: &mut egui::Ui,
    world: &mut rusty_ecs::World,
    id: u32,
    rows: [Row; N],
) {
    for (label, mut value, range, op) in rows {
        let edited = ui
            .horizontal(|ui| {
                ui.label(label);
                ui.add(egui::DragValue::new(&mut value).speed(0.05).ranged(range))
                    .changed()
            })
            .inner;
        if edited {
            write(world, id, |p| op(p, value));
        }
    }
}

/// The sight and blocking layer masks.
fn draw_masks(ui: &mut egui::Ui, world: &mut rusty_ecs::World, id: u32, p: &Perception) {
    let masks: [(&str, u32, MaskOp); 2] = [
        ("Sight Mask:", p.sight_mask, ops::set_sight_mask),
        ("Blocking Mask:", p.blocking_mask, ops::set_blocking_mask),
    ];
    for (label, mask, op) in masks {
        if let Some(next) = mask_row(ui, label, mask).filter(|&next| next != mask) {
            write(world, id, |p| op(p, next));
        }
    }
}

/// A layer mask as a number with Everything / Nothing shortcuts (bit `i` = layer
/// `i`); the new mask when edited.
fn mask_row(ui: &mut egui::Ui, label: &str, mask: u32) -> Option<u32> {
    ui.horizontal(|ui| {
        ui.label(label);
        let mut value = mask;
        let mut next = None;
        if ui
            .add(egui::DragValue::new(&mut value).hexadecimal(8, false, true))
            .changed()
        {
            next = Some(value);
        }
        if ui.small_button("Everything").clicked() {
            next = Some(u32::MAX);
        }
        if ui.small_button("Nothing").clicked() {
            next = Some(0);
        }
        next
    })
    .inner
}

/// What the agent knows, one line per known target: read-only, since that memory is the
/// senses' own.
fn draw_known(ui: &mut egui::Ui, p: &Perception) {
    if p.memory.known.is_empty() {
        return;
    }
    ui.separator();
    ui.label("Known (runtime):");
    for (target, k) in &p.memory.known {
        let seen = if k.sensed { " (sensed)" } else { "" };
        ui.label(format!(
            "    #{target} by {}: [{:.1}, {:.1}, {:.1}], {:.1} s{seen}",
            k.sense.name(),
            k.position.x,
            k.position.y,
            k.position.z,
            k.age
        ));
    }
}

impl crate::inspector::components::add::AddEntry for rusty_components::AIPerceptionComponent {
    const CATEGORY: crate::inspector::components::add::Category =
        crate::inspector::components::add::Category::Ai;
    const LABEL: &'static str = "AI Perception";
    const ICON: &'static str = egui_phosphor::regular::EYE;
}
