//! A THIN client of `authoring::physics::breakable`, the ops the `Breakable.*` Lua setters call.

use crate::inspector::components::card::{component_card, remove_component};
use crate::widgets::DragRange;
use egui_phosphor::regular as icon;
use rusty_components::BreakableComponent;
use rusty_edit::authoring::physics::breakable as ops;
use rusty_edit::authoring::ComponentKind;

type Row = (&'static str, f32, fn(&mut BreakableComponent, f32));

pub fn draw_breakable(ui: &mut egui::Ui, world: &mut rusty_ecs::World, id: u32) {
    let Some(b) = world.breakable(id).map(|b| b.clone()) else {
        return;
    };
    let mut remove = false;
    let rows: [Row; 4] = [
        (
            "Damage Threshold:",
            b.damage_threshold,
            ops::set_damage_threshold,
        ),
        (
            "Impact Threshold (N·s, 0 never):",
            b.impact_threshold,
            ops::set_impact_threshold,
        ),
        ("Impulse (N·s):", b.impulse, ops::set_impulse),
        ("Lifetime (s, 0 keeps):", b.lifetime, ops::set_lifetime),
    ];
    component_card(ui, icon::HAMMER, "Breakable", Some(&mut remove), |ui| {
        for (label, mut value, op) in rows {
            ui.horizontal(|ui| {
                ui.label(label);
                let drag = egui::DragValue::new(&mut value)
                    .speed(0.1)
                    .ranged(0.0..=f32::MAX);
                if ui.add(drag).changed() {
                    if let Some(mut live) = world.breakable_mut(id) {
                        op(&mut live, value);
                    }
                }
            });
        }
        if b.broken {
            ui.label("Broken");
        }
    });
    if remove {
        remove_component(world, id, ComponentKind::Breakable);
    }
}

impl crate::inspector::components::add::AddEntry for BreakableComponent {
    const CATEGORY: crate::inspector::components::add::Category =
        crate::inspector::components::add::Category::Physics;
    const LABEL: &'static str = "Breakable";
    const ICON: &'static str = icon::HAMMER;
}
