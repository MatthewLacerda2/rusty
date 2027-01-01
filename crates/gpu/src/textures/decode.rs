use image::GenericImageView;

use super::{compressed, deep, finalize_texture, sampler, upload};
use super::{GpuTexture, MipSettings, Mips, TextureKind, Uploader, DATA_FORMAT};
use rusty_asset::sidecar::{TextureSettings, TextureType};
use rusty_asset::texture_import::{self, Texels};
use rusty_asset::MapRef;

/// `decoded` on the GPU, its chain filled.
pub fn upload_decoded(
    (device, writes, mips): Uploader,
    layout: &wgpu::BindGroupLayout,
    (map, kind): (&MapRef, TextureKind),
    decoded: &Decoded,
) -> GpuTexture {
    let import = &decoded.import;
    let srgb = !texture_import::is_linear(import);
    let texture = match &decoded.loaded.texels {
        Texels::Blocks(blocks) => {
            let texture = compressed::upload((device, writes), map.as_str(), blocks, srgb);
            finalize_texture(
                device,
                layout,
                texture,
                (sampler(device, import), import.filter_mode),
                Some(map.as_str()),
            )
        }
        Texels::Image(img) => upload_image(
            (device, writes, mips),
            layout,
            (map.as_str(), kind),
            (img, import),
        ),
    };
    described(texture, kind, decoded)
}

fn upload_image(
    (device, writes, mips): Uploader,
    layout: &wgpu::BindGroupLayout,
    (path, kind): (&str, TextureKind),
    (img, import): (&image::DynamicImage, &TextureSettings),
) -> GpuTexture {
    let (width, height) = img.dimensions();
    let levels = MipSettings::for_map(import, kind).levels(width, height);
    let gpu = (device, writes);
    let srgb = !texture_import::is_linear(import);
    let halves = match img.as_rgba16() {
        Some(image) if deep::wanted(import, img, kind) => Some(deep::signed_texels(image)),
        None if deep::wanted(import, img, kind) => Some(deep::signed_texels(&img.to_rgba16())),
        _ => deep::linear_texels(import, img),
    };
    let texture = match halves {
        Some(texels) => {
            let texture = deep::upload(gpu, path, ((width, height), &texels), levels);
            (texture, deep::DEEP_FORMAT)
        }
        None => (
            upload(gpu, path, &img.to_rgba8(), (levels, srgb)),
            DATA_FORMAT,
        ),
    };
    finish_image(
        (device, writes, mips),
        layout,
        (path, texture),
        (import, kind),
    )
}

/// Once its first level is whole.
pub fn finish_image(
    (device, (queue, _), mips): Uploader,
    layout: &wgpu::BindGroupLayout,
    (path, texture): (&str, (wgpu::Texture, wgpu::TextureFormat)),
    (import, kind): (&TextureSettings, TextureKind),
) -> GpuTexture {
    let settings = MipSettings::for_map(import, kind);
    mips.generate(device, queue, &texture.0, settings.kind);
    finalize_texture(
        device,
        layout,
        texture,
        (sampler(device, import), import.filter_mode),
        Some(path),
    )
}

/// `texture` with what its file says of it.
pub fn described(texture: GpuTexture, kind: TextureKind, from: &Decoded) -> GpuTexture {
    let Decoded { import, loaded } = from;
    let mips = import
        .stream_mipmaps
        .then(|| Mips::of(&texture.texture, kind));
    GpuTexture {
        source_size: loaded.source_size,
        single_channel: import.texture_type == TextureType::SingleChannel,
        deep_normal: loaded.deep_normal,
        signed_normal: loaded.deep_normal && kind == TextureKind::Normal,
        normal_variance: match &loaded.texels {
            Texels::Blocks(b) if b.format == texture_import::BlockFormat::Bc5 => Some(b.variance),
            _ => None,
        },
        mips: mips.flatten(),
        ..texture
    }
}

pub struct Decoded {
    pub import: TextureSettings,
    pub loaded: texture_import::Loaded,
}

impl Decoded {
    /// What the read handed over: a compressed cache's levels, or a source decoded whole.
    pub fn texel_bytes(&self) -> u64 {
        match &self.loaded.texels {
            Texels::Blocks(b) => b.levels.iter().map(|l| l.len() as u64).sum(),
            Texels::Image(img) => img.as_bytes().len() as u64,
        }
    }
}

pub fn decode(map: &MapRef, kind: TextureKind, features: wgpu::Features) -> Option<Decoded> {
    decode_skipping(map, kind, features, 0)
}

pub fn decode_skipping(
    map: &MapRef,
    kind: TextureKind,
    features: wgpu::Features,
    skip: u32,
) -> Option<Decoded> {
    let file = map.file()?;
    let import = rusty_asset::sidecar::texture(&file);
    let compress = compressed::wanted_for(map.as_str(), features, &import, kind);
    let loaded = texture_import::load_skipping(&file, &import, kind, compress, skip)?;
    Some(Decoded { import, loaded })
}
