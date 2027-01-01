//! A THIN client: every write goes through the `authoring::audio::sound_zone` ops the
//! `SoundZone.*` Lua setters call. `Audio.BakePaths()` reads the box.

use egui_phosphor::regular as icon;

use crate::inspector::components::add::{AddEntry, Category};
use crate::inspector::components::card::{component_card, remove_component};
use crate::inspector::components::gameplay::physics::vec3_row;
use rusty_components::SoundZoneComponent;
use rusty_edit::authoring::audio::sound_zone as ops;
use rusty_edit::authoring::ComponentKind;

fn write(world: &mut rusty_ecs::World, id: u32, op: impl FnOnce(&mut SoundZoneComponent)) {
    if let Some(mut z) = world.sound_zone_mut(id) {
        op(&mut z);
    }
}

pub fn draw(ui: &mut egui::Ui, world: &mut rusty_ecs::World, id: u32) {
    let Some(z) = world.sound_zone(id).map(|z| z.clone()) else {
        return;
    };
    let mut remove = false;
    component_card(ui, icon::SELECTION, "Sound Zone", Some(&mut remove), |ui| {
        let mut active = z.active;
        if ui.checkbox(&mut active, "Active").changed() {
            write(world, id, |z| ops::set_active(z, active));
        }
        if let Some(c) = vec3_row(ui, "Center:", z.center) {
            write(world, id, |z| ops::set_center(z, c));
        }
        if let Some(s) = vec3_row(ui, "Size:", z.size) {
            write(world, id, |z| ops::set_size(z, s));
        }
        ui.label("One zone of the sound paths: Audio.BakePaths() reads it");
    });
    if remove {
        remove_component(world, id, ComponentKind::SoundZone);
    }
}

impl AddEntry for SoundZoneComponent {
    const CATEGORY: Category = Category::Audio;
    const LABEL: &'static str = "Sound Zone";
    const ICON: &'static str = icon::SELECTION;
}
