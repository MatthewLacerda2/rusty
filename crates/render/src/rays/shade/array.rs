//! The GPU objects behind a ray hit's maps.

use wgpu::util::DeviceExt;

use super::maps::{Layers, NONE};
use crate::gpu::ops::CountedDevice as _;
use crate::gpu::textures::mips::view_format;
use crate::gpu::textures::TextureKind;

/// `rt/resample.wgsl`'s target.
pub(super) const SIZE: u32 = 256;

pub(super) fn sampler(device: &wgpu::Device, mode: wgpu::AddressMode) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Ray Shade Sampler"),
        address_mode_u: mode,
        address_mode_v: mode,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    })
}

pub(super) fn array(device: &wgpu::Device, layers: u32) -> wgpu::Texture {
    use wgpu::TextureUsages as U;
    device.counted_texture(&wgpu::TextureDescriptor {
        label: Some("Ray Shade Maps"),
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

pub(super) fn layers_buffer(device: &wgpu::Device, slots: &[Layers]) -> wgpu::Buffer {
    let none = [NONE];
    device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
        label: Some("Ray Shade Map Layers"),
        contents: bytemuck::cast_slice(if slots.is_empty() { &none } else { slots }),
        usage: wgpu::BufferUsages::STORAGE,
    })
}

pub(super) fn array_view(texture: &wgpu::Texture) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}
