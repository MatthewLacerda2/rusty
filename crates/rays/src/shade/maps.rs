use std::rc::{Rc, Weak};

use super::array::{array, array_view, format_for, formats, layers_buffer, sampler, SIZE};
use super::pass::ShadePasses;
use rusty_gpu::ops::CountedQueue as _;
use rusty_gpu::textures::{GpuTexture, MipGenerator, TextureKind};

/// `rt/shade.wgsl`'s `NO_LAYER`.
const NO_LAYER: u32 = u32::MAX;
/// A material's layer for each of its maps, as `rt/shade.wgsl` reads them.
pub type Layers = [u32; 4];
pub const NONE: Layers = [NO_LAYER; 4];

/// The maps a ray hit reads, a layer each in one array at 256 texels with mips.
pub struct HitMaps {
    pub view: wgpu::TextureView,
    pub layers: wgpu::Buffer,
    pub clamp: wgpu::Sampler,
    pub repeat: wgpu::Sampler,
    texture: wgpu::Texture,
    packed: Vec<Packed>,
    slots: Vec<Layers>,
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
    pub fn new(device: &wgpu::Device) -> Self {
        let texture = array(device, 1, formats()[0]);
        Self {
            view: array_view(&texture),
            layers: layers_buffer(device, &[]),
            clamp: rusty_gpu::linear_clamp(device),
            repeat: sampler(device, wgpu::AddressMode::Repeat),
            texture,
            packed: Vec::new(),
            slots: Vec::new(),
        }
    }

    /// Re-packs changed layers, all on a new count; how many.
    pub fn pack(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        (passes, mips): (&ShadePasses, &MipGenerator),
        maps: &[Rc<GpuTexture>],
    ) -> usize {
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
        for &layer in &stale {
            mips.generate_layer(device, queue, (&self.texture, layer), TextureKind::Colour);
        }
        stale.len()
    }

    /// Each material record's layers.
    pub fn wear(&mut self, device: &wgpu::Device, slots: Vec<Layers>) {
        if slots != self.slots {
            self.layers = layers_buffer(device, &slots);
            self.slots = slots;
        }
    }

    /// A test hook: how many maps it holds.
    #[doc(hidden)]
    pub fn count(&self) -> u32 {
        self.texture.size().depth_or_array_layers
    }
}
