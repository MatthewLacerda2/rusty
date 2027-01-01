//! An uploaded texture and its making; `render::gpu::textures` keeps them.

pub mod compressed;
mod decode;
pub mod deep;
pub mod kind_watch;
pub mod mips;
mod resident;
mod sampler;

use std::collections::HashMap;
use std::rc::Rc;

use crate::ops::{CountedDevice as _, CountedQueue as _, Writes};
pub use decode::{decode, decode_skipping, described, finish_image, upload_decoded, Decoded};
use mips::full_chain_len;
pub use mips::{MipGenerator, MipSettings, TextureKind};
pub use resident::Mips;
use rusty_asset::sidecar::{FilterMode, TextureSettings};
use rusty_asset::texture_import::variance::VarianceTable;
use rusty_asset::MapRef;
use rusty_scene::revision::Revisioned;
pub use sampler::{sampler, ui_sampler, TRILINEAR_ANISOTROPY};

/// Colour is authored in sRGB, so the colour view decodes it on sample.
const IMAGE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8UnormSrgb;
/// The same bytes undecoded: data maps store raw values (glTF 2.0).
pub const DATA_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// What is kept from it names its revision.
pub type Uploaded = Revisioned<HashMap<MapRef, Rc<GpuTexture>>>;

pub struct GpuTexture {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    pub data_view: wgpu::TextureView,
    pub sampler: wgpu::Sampler,
    pub filter: rusty_asset::sidecar::FilterMode,
    pub bind_group: wgpu::BindGroup,
    pub source_size: (u32, u32),
    pub single_channel: bool,
    pub normal_variance: Option<VarianceTable>,
    pub deep_normal: bool,
    pub signed_normal: bool,
    /// Set when the texture may stream: which of its levels are resident.
    pub mips: Option<Mips>,
    /// New per upload, kept by a streamed re-make: what its texels are.
    pub content: Rc<()>,
}

pub fn create_default_checkerboard_texture(
    (device, writes, mips): Uploader,
    layout: &wgpu::BindGroupLayout,
) -> GpuTexture {
    let label = "Default Checkerboard Texture";
    // In texels.
    let checker = checkerboard(256, 32);
    let texture = upload(
        (device, writes),
        label,
        &checker,
        (full_chain_len(256, 256), true),
    );
    mips.generate(device, writes.0, &texture, TextureKind::Colour);
    let sampler = default_sampler(device);
    finalize_texture(device, layout, (texture, DATA_FORMAT), sampler, Some(label))
}

pub fn create_soft_disc_texture(
    (device, writes, mips): Uploader,
    layout: &wgpu::BindGroupLayout,
) -> GpuTexture {
    let label = "Default Particle Texture";
    let side = SOFT_DISC_SIDE;
    let disc = soft_disc(side);
    let levels = (full_chain_len(side, side), true);
    let texture = upload((device, writes), label, &disc, levels);
    mips.generate(device, writes.0, &texture, TextureKind::Colour);
    let sampler = default_sampler(device);
    finalize_texture(device, layout, (texture, DATA_FORMAT), sampler, Some(label))
}

pub fn create_white_texture(
    (device, writes): (&wgpu::Device, Writes),
    layout: &wgpu::BindGroupLayout,
) -> GpuTexture {
    let label = "White Texture";
    let white = image::RgbaImage::from_pixel(1, 1, image::Rgba([255; 4]));
    let texture = upload((device, writes), label, &white, (1, true));
    let sampler = default_sampler(device);
    finalize_texture(device, layout, (texture, DATA_FORMAT), sampler, Some(label))
}

pub fn finalize_texture(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    (texture, data_format): (wgpu::Texture, wgpu::TextureFormat),
    (sampler, filter): (wgpu::Sampler, FilterMode),
    label: Option<&str>,
) -> GpuTexture {
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let data_view = texture.create_view(&wgpu::TextureViewDescriptor {
        format: Some(data_format),
        ..Default::default()
    });
    let bind_group = device.counted_bind_group(&wgpu::BindGroupDescriptor {
        label,
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(&sampler),
            },
        ],
    });

    let size = texture.size();
    GpuTexture {
        texture,
        view,
        data_view,
        sampler,
        filter,
        bind_group,
        source_size: (size.width, size.height),
        single_channel: false,
        normal_variance: None,
        deep_normal: false,
        signed_normal: false,
        mips: None,
        content: Rc::new(()),
    }
}

fn default_sampler(device: &wgpu::Device) -> (wgpu::Sampler, FilterMode) {
    let settings = TextureSettings::default();
    (sampler(device, &settings), settings.filter_mode)
}

pub type Uploader<'a> = (&'a wgpu::Device, Writes<'a>, &'a MipGenerator);

pub fn upload(
    (device, writes): (&wgpu::Device, Writes),
    label: &str,
    image: &image::RgbaImage,
    (levels, srgb): (u32, bool),
) -> wgpu::Texture {
    let texture = blank(device, label, image.dimensions(), (levels, srgb));
    write_base(writes, &texture, image, 4);
    texture
}

pub fn blank(
    device: &wgpu::Device,
    label: &str,
    (width, height): (u32, u32),
    (levels, srgb): (u32, bool),
) -> wgpu::Texture {
    device.counted_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: extent(width, height),
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: if srgb { IMAGE_FORMAT } else { DATA_FORMAT },
        usage: usage(levels),
        view_formats: if srgb {
            &[DATA_FORMAT]
        } else {
            &[IMAGE_FORMAT]
        },
    })
}

thread_local! {
    static READ_BACK: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A test hook: what this thread uploads from now on can be read back.
#[doc(hidden)]
pub fn read_back_uploads() {
    READ_BACK.set(true);
}

fn usage(levels: u32) -> wgpu::TextureUsages {
    let mut usage = wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST;
    if READ_BACK.get() {
        usage |= wgpu::TextureUsages::COPY_SRC;
    }
    if levels > 1 {
        // Streaming copies a shorter chain out of it.
        usage |= wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC;
    }
    usage
}

fn write_base(writes: Writes, texture: &wgpu::Texture, bytes: &[u8], texel: u32) {
    write_rows(writes, texture, (bytes, texel), (0, texture.height()));
}

/// `texel` in bytes.
pub fn write_rows(
    (queue, staging): Writes,
    texture: &wgpu::Texture,
    (bytes, texel): (&[u8], u32),
    (y, rows): (u32, u32),
) {
    let width = texture.width();
    queue.counted_write_texture(
        staging,
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: 0,
            origin: wgpu::Origin3d { x: 0, y, z: 0 },
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(texel * width),
            rows_per_image: Some(rows),
        },
        extent(width, rows),
    );
}

pub fn extent(width: u32, height: u32) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

fn checkerboard(side: u32, cell: u32) -> image::RgbaImage {
    image::RgbaImage::from_fn(side, side, |x, y| match (x / cell + y / cell) % 2 {
        0 => image::Rgba([28, 30, 42, 255]),
        _ => image::Rgba([52, 45, 78, 255]),
    })
}

/// In texels.
const SOFT_DISC_SIDE: u32 = 64;

pub fn soft_disc(side: u32) -> image::RgbaImage {
    let half = side as f32 * 0.5;
    image::RgbaImage::from_fn(side, side, |x, y| {
        let (dx, dy) = (x as f32 + 0.5 - half, y as f32 + 0.5 - half);
        let t = (1.0 - (dx * dx + dy * dy).sqrt() / half).clamp(0.0, 1.0);
        let alpha = t * t * (3.0 - 2.0 * t);
        image::Rgba([255, 255, 255, (alpha * 255.0).round() as u8])
    })
}

pub fn open(map: &MapRef, kind: TextureKind) -> Option<image::RgbaImage> {
    use rusty_asset::texture_import::{decoded, to_rgba8};
    Some(to_rgba8(&decoded(&map.file()?).ok()?, kind))
}

#[cfg(test)]
mod formats_tests;
#[cfg(test)]
mod soft_disc_tests;
