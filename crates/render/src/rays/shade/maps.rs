//! Static materials' maps in one array a ray hit reads, a layer a map at `SIZE` with mips.
//! A metallic texel's sRGB round trip keeps it within an 8-bit step.

use crate::gpu::ops::{remade, KeptList};
use std::rc::Rc;

use crate::gpu::textures::{GpuTexture, TextureKind};
use crate::Renderer;
use rusty_asset::MapRef;
use rusty_components::MaterialAsset;
use rusty_rays::shade::{HitMaps, NONE};
use rusty_scene::revision::Revision;
use rusty_scene::{Scene, SceneId};

/// In `rays_map_layers`' order, which keeps a layer past the limit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Role {
    BaseColour,
    Emissive,
    Metallic,
    Roughness,
}

impl Role {
    const ALL: [Role; 4] = [
        Role::BaseColour,
        Role::Emissive,
        Role::Metallic,
        Role::Roughness,
    ];

    fn map(self, m: &MaterialAsset) -> Option<&MapRef> {
        match self {
            Role::BaseColour => m.base_color_map.as_ref(),
            Role::Emissive => m.emissive_map.as_ref(),
            Role::Metallic => m.metallic_map.as_ref(),
            Role::Roughness => m.roughness_map.as_ref(),
        }
    }

    fn kind(self) -> TextureKind {
        match self {
            Role::BaseColour | Role::Emissive => TextureKind::Colour,
            Role::Metallic | Role::Roughness => TextureKind::Mask,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct MadeFrom {
    scene: SceneId,
    materials: Revision,
    /// The uploads', the fallbacks'.
    textures: [Revision; 2],
    records: Revision,
}

/// 256 take 87 MiB.
fn map_limit(layers: u32) -> usize {
    layers.min(256) as usize
}

/// Keeps the first `limit` resident `keys`, returning their textures.
fn layered<K: Copy, T>(
    keys: &mut Vec<K>,
    limit: usize,
    resident: impl Fn(K) -> Option<T>,
) -> Vec<T> {
    let mut textures = Vec::with_capacity(keys.len().min(limit));
    keys.retain(|&key| match resident(key) {
        Some(t) if textures.len() < limit => {
            textures.push(t);
            true
        }
        _ => false,
    });
    textures
}

impl Renderer {
    /// The resident maps a static material wears, packed; each material record's layers.
    pub(super) fn refresh_ray_maps(&mut self, scene: &Scene) {
        let from = Some(MadeFrom {
            scene: scene.id(),
            materials: scene.materials.revision(),
            textures: [
                self.gpu_textures.revision(),
                self.texture_fallbacks.revision(),
            ],
            records: self.retained.records.layout(),
        });
        if self.ray_shade.maps.is_some() && self.ray_shade.maps_from == from {
            return;
        }
        #[cfg(test)]
        {
            self.ray_shade.maps_gathered += 1;
        }
        remade(KeptList::RayMaps);
        let worn: Vec<_> = scene
            .materials
            .iter()
            .flat_map(|(name, m)| Role::ALL.map(|role| Some((name, (role, role.map(m)?)))))
            .flatten()
            .collect();
        let limit = map_limit(self.device.limits().max_texture_array_layers);
        let mut keys: Vec<_> = worn.iter().map(|&(_, key)| key).collect();
        keys.sort();
        keys.dedup();
        let resident = |(role, map): (Role, &MapRef)| self.texture_for(map, role.kind());
        let textures = layered(&mut keys, limit, resident);
        self.pack_ray_maps(&textures);
        let records = &self.retained.records;
        let mut slots = vec![NONE; records.table().records().0.len()];
        for (name, key) in worn {
            let Ok(layer) = keys.binary_search(&key) else {
                continue;
            };
            for (_, slot) in records.variants_of(scene.id(), name) {
                if let Some(at) = slots.get_mut(slot as usize) {
                    at[key.0 as usize] = layer as u32;
                }
            }
        }
        let maps = self.ray_shade.maps.as_mut().expect("packed above");
        maps.wear(&self.device, slots);
        self.ray_shade.maps_from = from;
    }

    fn pack_ray_maps(&mut self, textures: &[Rc<GpuTexture>]) {
        let rays = &mut self.ray_shade;
        if rays.maps.is_none() {
            #[cfg(test)]
            {
                rays.maps_builds += 1;
            }
            rays.maps = Some(HitMaps::new(&self.device));
        }
        let maps = rays.maps.as_mut().expect("made above");
        let passes = (&self.post_passes.ray_shade, &self.mip_generator);
        let packed = maps.pack((&self.device, &self.queue), passes, textures);
        #[cfg(test)]
        {
            rays.layers_packed += packed;
        }
        #[cfg(not(test))]
        let _ = packed;
    }
}

#[cfg(test)]
mod tests {
    use super::{layered, map_limit, Role};

    #[test]
    fn the_maps_stay_at_256_on_a_gpu_with_more_layers() {
        assert_eq!([128, 1548].map(map_limit), [128, 256]);
    }

    #[test]
    fn past_the_layer_limit_a_metallic_map_goes_without_before_a_base_colour_map() {
        let mut keys = vec![
            (Role::Metallic, "a"),
            (Role::BaseColour, "z"),
            (Role::Metallic, "b"),
            (Role::BaseColour, "missing"),
        ];
        keys.sort();
        let resident = |(_, name): (Role, &'static str)| (name != "missing").then_some(name);
        let textures = layered(&mut keys, 2, resident);
        assert_eq!(textures, ["z", "a"], "a map not resident takes no layer");
        assert_eq!(keys, [(Role::BaseColour, "z"), (Role::Metallic, "a")]);
    }
}
