//! Static materials' maps in one array a ray hit reads, a layer a map at `SIZE` with mips.
//! A metallic texel's sRGB round trip keeps it within an 8-bit step.

use std::rc::{Rc, Weak};

use wgpu::util::DeviceExt;

use super::pass::RayPasses;
use crate::gpu::ops::{CountedDevice as _, CountedQueue as _};
use crate::gpu::textures::mips::view_format;
use crate::gpu::textures::{GpuTexture, TextureKind};
use crate::Renderer;
use rusty_asset::MapRef;
use rusty_components::MaterialAsset;
use rusty_scene::Scene;

/// `ssr_rays.wgsl`'s `NO_LAYER`.
const NO_LAYER: u32 = u32::MAX;
/// Per [`Role`], a `vec4<u32>`.
type Layers = [u32; 4];
const NONE: Layers = [NO_LAYER; 4];
/// `ssr_rays.wgsl`'s `fs_resample` target.
const SIZE: u32 = 256;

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

fn sampler(device: &wgpu::Device, mode: wgpu::AddressMode) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("SSR Rays Sampler"),
        address_mode_u: mode,
        address_mode_v: mode,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    })
}

fn array(device: &wgpu::Device, layers: u32) -> wgpu::Texture {
    use wgpu::TextureUsages as U;
    device.counted_texture(&wgpu::TextureDescriptor {
        label: Some("SSR Rays Maps"),
        size: wgpu::Extent3d {
            width: SIZE,
            height: SIZE,
            depth_or_array_layers: layers.max(1),
        },
        mip_level_count: SIZE.ilog2() + 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: view_format(TextureKind::Colour),
        usage: U::TEXTURE_BINDING | U::RENDER_ATTACHMENT,
        view_formats: &[],
    })
}

fn layers_buffer(device: &wgpu::Device, slots: &[Layers]) -> wgpu::Buffer {
    let none = [NONE];
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("SSR Rays Map Layers"),
        contents: bytemuck::cast_slice(if slots.is_empty() { &none } else { slots }),
        usage: wgpu::BufferUsages::STORAGE,
    })
}

impl HitMaps {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let texture = array(device, 1);
        Self {
            view: array_view(&texture),
            layers: layers_buffer(device, &[]),
            clamp: crate::gpu::linear_clamp(device),
            repeat: sampler(device, wgpu::AddressMode::Repeat),
            texture,
            packed: Vec::new(),
            slots: Vec::new(),
            unmipped: Vec::new(),
        }
    }

    /// Re-packs changed layers, all on a new count; how many.
    fn pack(
        &mut self,
        gpu: (&wgpu::Device, &wgpu::Queue),
        passes: &RayPasses,
        maps: &[Rc<GpuTexture>],
    ) -> usize {
        let (device, queue) = gpu;
        let whole = self.packed.len() != maps.len();
        let stale: Vec<u32> = (0..)
            .zip(maps)
            .filter(|(at, map)| whole || !self.packed[*at as usize].holds(map))
            .map(|(at, _)| at)
            .collect();
        if whole {
            self.texture = array(device, maps.len() as u32);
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
            passes.resample(device, &mut encoder, (&map.view, &self.clamp), &target);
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

fn array_view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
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
        let worn: Vec<_> = scene
            .materials
            .iter()
            .flat_map(|(name, m)| Role::ALL.map(|role| Some((name, (role, role.map(m)?)))))
            .flatten()
            .collect();
        let limit = self.device.limits().max_texture_array_layers as usize;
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
        let maps = self.ssr_rays.maps.as_mut().expect("packed above");
        if slots != maps.slots {
            maps.layers = layers_buffer(&self.device, &slots);
            maps.slots = slots;
        }
    }

    fn pack_ray_maps(&mut self, textures: &[Rc<GpuTexture>]) {
        let rays = &mut self.ssr_rays;
        if rays.maps.is_none() {
            #[cfg(test)]
            {
                rays.maps_builds += 1;
            }
            rays.maps = Some(HitMaps::new(&self.device));
        }
        let maps = rays.maps.as_mut().expect("made above");
        let passes = &self.post_passes.ssr.rays;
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
    use super::{layered, Role};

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
