use crate::gpu::ops::CountedDevice as _;
use image::{DynamicImage, ImageBuffer, Rgba};

use super::extent;
use crate::GpuTexture;
use rusty_asset::sidecar::{TextureSettings, TextureType};
use rusty_asset::texture_import::{is_hdr, keeps_deep, TextureKind};
use rusty_core::color::f32_to_f16;

/// Half floats, not `Rgba16Unorm`: that needs a device feature and filters only where the
/// adapter allows; this is core, filterable and renderable.
pub(crate) const DEEP_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// The record's `use_normal_map` for a normal map stored signed: the shader reads
/// its x, y and z as they are, with no `* 2 - 1`.
pub(crate) const SIGNED_NORMAL_MAP: u32 = 3;

pub(crate) fn wanted(import: &TextureSettings, img: &DynamicImage, kind: TextureKind) -> bool {
    kind == TextureKind::Normal && keeps_deep(import, img.color())
}

/// A normal slot never takes an 8-bit upload of a 16-bit normal map: it gets its own copy.
pub(crate) fn serves(tex: &GpuTexture, kind: TextureKind) -> bool {
    if tex.deep_normal {
        return tex.signed_normal == (kind == TextureKind::Normal);
    }
    super::compressed::reads_as(tex.texture.format(), kind)
}

pub(crate) fn holds_radiance(tex: &GpuTexture) -> bool {
    match tex.texture.format() {
        wgpu::TextureFormat::Bc6hRgbUfloat => true,
        format => format == DEEP_FORMAT && !tex.signed_normal,
    }
}

/// One channel as uploaded: x, y and z signed (`v * 2 - 1`), where half floats are
/// finest near flat's 0; alpha as the file's 0..1.
pub(crate) fn stored(channel: usize, v: u16) -> u16 {
    let unit = f64::from(v) / 65535.0;
    let value = if channel < 3 { unit * 2.0 - 1.0 } else { unit };
    f32_to_f16(value as f32)
}

pub(super) fn signed_texels(image: &ImageBuffer<Rgba<u16>, Vec<u16>>) -> Vec<u8> {
    let channels = image.as_raw().iter().enumerate();
    channels
        .flat_map(|(i, &v)| stored(i % 4, v).to_le_bytes())
        .collect()
}

/// Never bytes: a colour slot reads those through the sRGB curve.
pub(super) fn linear_texels(import: &TextureSettings, image: &DynamicImage) -> Option<Vec<u8>> {
    if !is_hdr(image.color()) {
        return None;
    }
    let top = match import.texture_type {
        TextureType::Default => f32::MAX,
        TextureType::NormalMap | TextureType::SingleChannel => 1.0,
    };
    let texels = image.to_rgba32f().into_raw().into_iter();
    let halves = texels.flat_map(|v| f32_to_f16(v.min(top)).to_le_bytes());
    Some(halves.collect())
}

pub(super) fn upload(
    (device, writes): (&wgpu::Device, crate::gpu::ops::Writes),
    label: &str,
    (size, texels): ((u32, u32), &[u8]),
    levels: u32,
) -> wgpu::Texture {
    let texture = blank(device, label, size, levels);
    super::write_base(writes, &texture, texels, 8);
    texture
}

pub(super) fn blank(
    device: &wgpu::Device,
    label: &str,
    (width, height): (u32, u32),
    levels: u32,
) -> wgpu::Texture {
    device.counted_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: extent(width, height),
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEEP_FORMAT,
        usage: super::usage(levels),
        view_formats: &[],
    })
}

#[cfg(test)]
mod draw_gpu_tests;
#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod tests;
