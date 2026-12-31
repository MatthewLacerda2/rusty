use crate::rehydrate::warn_once_of;
use crate::{MaterialAsset, MaterialComponent, Scene};

impl Scene {
    /// A library asset already under the key is kept, never overwritten: every attach path's rule.
    pub fn ensure_material_key(&mut self, id: u32) -> Option<String> {
        if !self.world.contains(id) {
            return None;
        }
        if !self.world.has_material(id) {
            self.world
                .set_material(id, Some(MaterialComponent::for_entity(id)));
        }
        let key = self.world.material(id)?.first().to_string();
        self.materials.entry(key.clone()).or_default();
        Some(key)
    }

    pub fn material_asset_of(&self, id: u32) -> Option<&MaterialAsset> {
        self.material_entry_of(id).map(|(_, asset)| asset)
    }

    pub fn material_entry_of(&self, id: u32) -> Option<(&str, &MaterialAsset)> {
        self.material_entry_at(id, 0)
    }

    pub fn material_entry_at(&self, id: u32, slot: usize) -> Option<(&str, &MaterialAsset)> {
        let material = self.world.material(id)?;
        let (key, asset) = self
            .materials
            .get_key_value(material.materials.get(slot)?)?;
        Some((key.as_str(), asset))
    }

    pub fn material_assets_of(&self, id: u32) -> impl Iterator<Item = &MaterialAsset> {
        let count = self.world.material(id).map_or(0, |m| m.materials.len());
        (0..count).filter_map(move |slot| self.material_entry_at(id, slot).map(|(_, a)| a))
    }

    /// Says, once per model and name, that a model's slot names no material and so draws the
    /// default. Said where it is drawn: defining the material first is never warned of. A
    /// primitive's names are no file's.
    pub fn warn_unworn(&self, id: u32, slot: usize) {
        let Some(material) = self.world.material(id) else {
            return;
        };
        let Some(name) = material.materials.get(slot) else {
            return;
        };
        let mesh = self.world.mesh(id);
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
}
