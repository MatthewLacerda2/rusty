//! Whether a slot is still the style's to set, and the material its model came with.

use rusty_components::material::entity_material_key;
use rusty_scene::{MaterialAsset, Scene};

use super::key::is_style_key;
use super::slot::Choice;
use crate::asset_instance::material_key;
use crate::authoring::material::measure::Model;
use crate::authoring::material_asset_from_import;

pub(super) fn own(id: u32, model: &Model, slot: usize) -> Choice {
    match &model.told[slot] {
        (Some(index), Some(data)) => Choice::Own(
            material_key(&model.path, data, *index),
            Box::new(material_asset_from_import(data)),
        ),
        _ => Choice::Own(entity_material_key(id), Box::default()),
    }
}

pub(super) fn by_hand(scene: &Scene, now: &str, model: &Model, slot: usize) -> bool {
    if is_style_key(now) {
        return false;
    }
    let mut imported = (model.materials.iter().enumerate())
        .map(|(i, data)| (i, material_key(&model.path, data, i)));
    if let Some((_, first)) = imported.find(|(_, key)| key == now) {
        // Another of the model's materials, not this slot's.
        let mine = &model.told[slot];
        let mine = mine.0.zip(mine.1.as_ref());
        return mine.is_none_or(|(i, data)| material_key(&model.path, data, i) != first);
    }
    // A material the file had before a re-import, or the default the model shares.
    if now
        .strip_prefix(&model.path)
        .is_some_and(|k| k.starts_with("::"))
    {
        return false;
    }
    let default = (now.strip_prefix("entity_"))
        .and_then(|k| k.strip_suffix("_material"))
        .is_some_and(|id| id.parse::<u32>().is_ok());
    let asset = scene.materials.get(now);
    !(default && asset.is_none_or(|a| *a == MaterialAsset::default()))
}
