//! Whether a slot is still the style's to set, and the name its model gave it.

use rusty_components::material::entity_material_key;
use rusty_scene::{MaterialAsset, Scene};

use super::key::is_style_key;
use super::slot::Choice;
use crate::authoring::material::measure::Model;

pub(super) fn own(id: u32, model: &Model, slot: usize) -> Choice {
    let name = model.told[slot].1.as_ref().map(|m| m.name.as_str());
    match name.filter(|n| !n.is_empty()) {
        Some(name) => Choice::Own(name.to_string()),
        None => Choice::Own(entity_material_key(id)),
    }
}

pub(super) fn by_hand(scene: &Scene, now: &str, model: &Model, slot: usize) -> bool {
    if is_style_key(now) {
        return false;
    }
    // A name no material has was not chosen (`Material.SetAt` refuses one): the model's file
    // had it before a re-import.
    let Some(asset) = scene.materials.get(now) else {
        return false;
    };
    if !now.is_empty() && model.materials.iter().any(|m| m.name == now) {
        // Another of the model's materials, not this slot's.
        let mine = model.told[slot].1.as_ref();
        return mine.is_none_or(|m| m.name != now);
    }
    // A material the scene kept from an earlier import, or the default the model shares.
    if now
        .strip_prefix(&model.path)
        .is_some_and(|k| k.starts_with("::"))
    {
        return false;
    }
    let default = (now.strip_prefix("entity_"))
        .and_then(|k| k.strip_suffix("_material"))
        .is_some_and(|id| id.parse::<u32>().is_ok());
    !(default && *asset == MaterialAsset::default())
}
