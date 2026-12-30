//! A slot naming no material draws the engine's default. A model's slots are named by its
//! file, so this is said where it is drawn: defining the material first is never warned of.

use rusty_scene::rehydrate::warn_once_of;
use rusty_scene::Scene;

/// Once per model and name. Only a model's slot: a primitive's names are no file's.
pub(super) fn warn(scene: &Scene, id: u32, slot: usize) {
    let Some(material) = scene.world.material(id) else {
        return;
    };
    let Some(name) = material.materials.get(slot) else {
        return;
    };
    let mesh = scene.world.mesh(id);
    let asset = mesh.as_ref().and_then(|m| m.asset_ref.as_deref());
    let Some((model, _)) = asset.and_then(|r| r.split_once(rusty_asset::REF_SEPARATOR)) else {
        return;
    };
    warn_once_of(&format!("unworn:{model}:{name}"), || {
        format!(
            "{model}: no material named {name:?}, so its slot draws the default \
             (Material.DefineAsset({name:?}, ...) dresses it)"
        )
    });
}

#[cfg(test)]
#[path = "unworn_gpu_tests.rs"]
mod tests;
