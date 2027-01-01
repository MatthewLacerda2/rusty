//! A THIN client: every write goes through the `authoring::audio::portal` ops the
//! `AudioPortal.*` Lua setters call. Play reads the box where it starts.

use egui_phosphor::regular as icon;

use crate::inspector::components::add::{AddEntry, Category};
use crate::inspector::components::card::{component_card, remove_component};
use crate::inspector::components::gameplay::physics::vec3_row;
use rusty_components::AudioPortalComponent;
use rusty_edit::authoring::audio::portal as ops;
use rusty_edit::authoring::ComponentKind;

fn write(world: &mut rusty_ecs::World, id: u32, op: impl FnOnce(&mut AudioPortalComponent)) {
    if let Some(mut z) = world.audio_portal_mut(id) {
        op(&mut z);
    }
}

pub fn draw(ui: &mut egui::Ui, world: &mut rusty_ecs::World, id: u32) {
    let Some(z) = world.audio_portal(id).map(|z| z.clone()) else {
        return;
    };
    let mut remove = false;
    component_card(ui, icon::DOOR, "Audio Portal", Some(&mut remove), |ui| {
        let mut open = z.open;
        if ui.checkbox(&mut open, "Open").changed() {
            write(world, id, |z| ops::set_open(z, open));
        }
        if let Some(c) = vec3_row(ui, "Center:", z.center) {
            write(world, id, |z| ops::set_center(z, c));
        }
        if let Some(s) = vec3_row(ui, "Size:", z.size) {
            write(world, id, |z| ops::set_size(z, s));
        }
        ui.label("While shut, no sound takes a route through the box");
    });
    if remove {
        remove_component(world, id, ComponentKind::AudioPortal);
    }
}

impl AddEntry for AudioPortalComponent {
    const CATEGORY: Category = Category::Audio;
    const LABEL: &'static str = "Audio Portal";
    const ICON: &'static str = icon::DOOR;
}
