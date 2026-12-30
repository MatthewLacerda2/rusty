//! Static materials' maps in one array a ray hit reads, a layer a map at `SIZE` with mips.
//! A metallic texel's sRGB round trip keeps it within an 8-bit step.

use crate::gpu::ops::{remade, KeptList};
use std::rc::{Rc, Weak};

use super::array::{array, array_view, format_for, formats, layers_buffer, sampler, SIZE};
use super::pass::ShadePasses;
use crate::gpu::ops::CountedQueue as _;
use crate::gpu::textures::{GpuTexture, TextureKind};
use crate::Renderer;
use rusty_asset::MapRef;
use rusty_components::MaterialAsset;
use rusty_scene::revision::Revision;
use rusty_scene::{Scene, SceneId};

/// `rt/shade.wgsl`'s `NO_LAYER`.
const NO_LAYER: u32 = u32::MAX;
/// Per [`Role`], a `vec4<u32>`.
pub(super) type Layers = [u32; 4];
pub(super) const NONE: Layers = [NO_LAYER; 4];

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

pub(super) struct HitMaps {
    pub view: wgpu::TextureView,
    pub layers: wgpu::Buffer,
    pub clamp: wgpu::Sampler,
    pub repeat: wgpu::Sampler,
    texture: wgpu::Texture,
    packed: Vec<Packed>,
    slots: Vec<Layers>,
    unmipped: Vec<u32>,
    made_from: Option<MadeFrom>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct MadeFrom {
    scene: SceneId,
    materials: Revision,
    /// The uploads', the fallbacks'.
    textures: [Revision; 2],
    records: Revision,
}

/// A layer's map's content, and its top's side when streamed below `SIZE`.
struct Packed {
    content: Weak<()>,
    coarse: Option<u32>,
}

impl Packed {
    fn of(map: &GpuTexture) -> Self {
        let size = map.texture.size();
        let top = size.width.min(size.height);
        let streamed = map.mips.is_some_and(|m| m.dropped > 0);
        Self {
            content: Rc::downgrade(&map.content),
            coarse: (streamed && top < SIZE).then_some(top),
        }
    }

    fn holds(&self, map: &GpuTexture) -> bool {
        let now = Self::of(map);
        self.content.ptr_eq(&now.content) && self.coarse == now.coarse
    }
}

impl HitMaps {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let texture = array(device, 1, formats()[0]);
        Self {
            view: array_view(&texture),
            layers: layers_buffer(device, &[]),
            clamp: crate::gpu::linear_clamp(device),
            repeat: sampler(device, wgpu::AddressMode::Repeat),
            texture,
            packed: Vec::new(),
            slots: Vec::new(),
            unmipped: Vec::new(),
            made_from: None,
        }
    }

    /// Re-packs changed layers, all on a new count; how many.
    fn pack(
        &mut self,
        gpu: (&wgpu::Device, &wgpu::Queue),
        passes: &ShadePasses,
        maps: &[Rc<GpuTexture>],
    ) -> usize {
        let (device, queue) = gpu;
        let format = format_for(maps);
        let whole = self.packed.len() != maps.len() || self.texture.format() != format;
        let stale: Vec<u32> = (0..)
            .zip(maps)
            .filter(|(at, map)| whole || !self.packed[*at as usize].holds(map))
            .map(|(at, _)| at)
            .collect();
        if whole {
            self.texture = array(device, maps.len() as u32, format);
            self.view = array_view(&self.texture);
        }
        if stale.is_empty() {
            self.packed.truncate(maps.len()); // none worn
            return 0;
        }
        let mut encoder = device.create_command_encoder(&Default::default());
        for &layer in &stale {
            let target = self.texture.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_mip_level: 0,
                mip_level_count: Some(1),
                base_array_layer: layer,
                array_layer_count: Some(1),
                ..Default::default()
            });
            let map = &maps[layer as usize];
            passes.resample(
                device,
                &mut encoder,
                (&map.view, &self.clamp),
                (&target, format),
            );
        }
        queue.counted_submit([encoder.finish()]);
        self.packed = maps.iter().map(|m| Packed::of(m)).collect();
        let count = stale.len();
        self.unmipped = stale;
        count
    }
}

#[cfg(test)]
impl HitMaps {
    pub(super) fn layers(&self) -> u32 {
        self.texture.size().depth_or_array_layers
    }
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
        if (self.ray_shade.maps.as_ref()).is_some_and(|m| m.made_from == from) {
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
        maps.made_from = from;
        if slots != maps.slots {
            maps.layers = layers_buffer(&self.device, &slots);
            maps.slots = slots;
        }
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
        let passes = &self.post_passes.ray_shade;
        let packed = maps.pack((&self.device, &self.queue), passes, textures);
        #[cfg(test)]
        {
            rays.layers_packed += packed;
        }
        #[cfg(not(test))]
        let _ = packed;
        let maps = rays.maps.as_mut().expect("made above");
        for layer in std::mem::take(&mut maps.unmipped) {
            let at = (&maps.texture, layer);
            (self.mip_generator).generate_layer(&self.device, &self.queue, at, TextureKind::Colour);
        }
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
