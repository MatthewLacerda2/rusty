//! The GPU objects behind a ray hit's maps.

use std::rc::Rc;

use wgpu::util::DeviceExt;

use super::maps::{Layers, NONE};
use crate::gpu::ops::CountedDevice as _;
use crate::gpu::textures::deep::{holds_radiance, DEEP_FORMAT};
use crate::gpu::textures::mips::view_format;
use crate::gpu::textures::{GpuTexture, TextureKind};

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

/// The array's format while it holds only 8-bit maps, and once one holds radiance above 1.
pub(super) fn formats() -> [wgpu::TextureFormat; 2] {
    [view_format(TextureKind::Colour), DEEP_FORMAT]
}

/// Twice the bytes for every layer, so only while an HDR map is worn.
pub(super) fn format_for(maps: &[Rc<GpuTexture>]) -> wgpu::TextureFormat {
    let [bytes, floats] = formats();
    match maps.iter().any(|map| holds_radiance(map)) {
        true => floats,
        false => bytes,
    }
}

pub(super) fn array(
    device: &wgpu::Device,
    layers: u32,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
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
        format,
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
