use std::rc::Rc;

use image::GenericImageView;

use super::{compressed, deep, sampler, upload, MipSettings, TextureKind, DATA_FORMAT};
use crate::{GpuTexture, Renderer};
use rusty_asset::sidecar::{TextureSettings, TextureType};
use rusty_asset::texture_import::{self, Texels};
use rusty_asset::MapRef;

impl Renderer {
    pub fn load_texture(&mut self, map: &MapRef) -> Rc<GpuTexture> {
        self.load_texture_as(map, TextureKind::Colour)
    }

    pub(crate) fn load_texture_as(&mut self, map: &MapRef, kind: TextureKind) -> Rc<GpuTexture> {
        let path_str = map.as_str();
        if let Some(tex) = self.gpu_textures.get(path_str) {
            self.texture_kinds.requested(path_str, kind, "material");
            if deep::serves(tex, kind) {
                return Rc::clone(tex);
            }
            return self.fallback(map, kind);
        }
        if self.texture_freshness.is_miss(path_str) {
            return Rc::clone(&self.default_texture);
        }
        // Never on disk: the default, uncached, until the frame that draws it registers it.
        if crate::render_texture::is_render_texture(path_str) {
            return Rc::clone(&self.default_texture);
        }

        let Some(tex) = self.upload_map(map, kind) else {
            self.texture_freshness.miss(path_str);
            return Rc::clone(&self.default_texture);
        };
        self.texture_kinds.uploaded(path_str, kind);
        self.uploads.add(compressed::gpu_bytes(&tex.texture));
        self.gpu_textures.insert(map.clone(), Rc::clone(&tex));
        tex
    }

    pub(crate) fn texture_for(&self, map: &MapRef, kind: TextureKind) -> Option<Rc<GpuTexture>> {
        let tex = self.gpu_textures.get(map)?;
        match deep::serves(tex, kind) {
            true => Some(Rc::clone(tex)),
            false => self.texture_fallbacks.get(map).cloned(),
        }
    }

    fn fallback(&mut self, map: &MapRef, kind: TextureKind) -> Rc<GpuTexture> {
        if let Some(tex) = self.texture_fallbacks.get(map) {
            return Rc::clone(tex);
        }
        let Some(tex) = self.upload_map(map, kind) else {
            return Rc::clone(&self.default_texture);
        };
        self.uploads.add(compressed::gpu_bytes(&tex.texture));
        self.texture_fallbacks.insert(map.clone(), Rc::clone(&tex));
        tex
    }

    pub(crate) fn upload_map(&self, map: &MapRef, kind: TextureKind) -> Option<Rc<GpuTexture>> {
        let decoded = decode(map, kind, self.device.features())?;
        Some(self.upload_decoded(map, kind, decoded))
    }

    pub(crate) fn install_decoded(
        &mut self,
        map: &MapRef,
        kind: TextureKind,
        decoded: Option<Decoded>,
    ) {
        if self.texture_for(map, kind).is_some() {
            return;
        }
        let first = !self.gpu_textures.contains_key(map);
        let Some(tex) = decoded.map(|d| self.upload_decoded(map, kind, d)) else {
            if first {
                self.texture_freshness.miss(map.as_str());
            }
            return;
        };
        self.install(map, kind, tex);
    }

    pub(super) fn install(&mut self, map: &MapRef, kind: TextureKind, tex: Rc<GpuTexture>) {
        let first = !self.gpu_textures.contains_key(map);
        self.uploads.add(compressed::gpu_bytes(&tex.texture));
        match first {
            true => {
                self.texture_kinds.uploaded(map.as_str(), kind);
                self.gpu_textures.insert(map.clone(), tex);
            }
            false => {
                self.texture_kinds.requested(map.as_str(), kind, "material");
                self.texture_fallbacks.insert(map.clone(), tex);
            }
        }
    }

    pub(crate) fn texture_settled(&self, map: &MapRef, kind: TextureKind) -> bool {
        self.texture_for(map, kind).is_some()
            || self.texture_freshness.is_miss(map.as_str())
            || crate::render_texture::is_render_texture(map.as_str())
    }

    fn upload_decoded(&self, map: &MapRef, kind: TextureKind, decoded: Decoded) -> Rc<GpuTexture> {
        Rc::new(self.upload_texture(map, kind, decoded))
    }

    pub(crate) fn upload_texture(
        &self,
        map: &MapRef,
        kind: TextureKind,
        decoded: Decoded,
    ) -> GpuTexture {
        let import = &decoded.import;
        let srgb = !texture_import::is_linear(import);
        let texture = match &decoded.loaded.texels {
            Texels::Blocks(blocks) => {
                let gpu = (&self.device, (&self.queue, &self.staging));
                let texture = compressed::upload(gpu, map.as_str(), blocks, srgb);
                Self::finalize_texture(
                    &self.device,
                    &self.texture_layout,
                    texture,
                    (sampler(&self.device, import), import.filter_mode),
                    Some(map.as_str()),
                )
            }
            Texels::Image(img) => self.upload_image_texture(map.as_str(), img, import, kind),
        };
        described(texture, kind, &decoded)
    }

    fn upload_image_texture(
        &self,
        path_str: &str,
        img: &image::DynamicImage,
        import: &TextureSettings,
        kind: TextureKind,
    ) -> GpuTexture {
        let settings = MipSettings::for_map(import, kind);
        let (width, height) = img.dimensions();
        let levels = settings.levels(width, height);
        let gpu = (&self.device, (&self.queue, &self.staging));
        let srgb = !texture_import::is_linear(import);
        let halves = match img.as_rgba16() {
            Some(image) if deep::wanted(import, img, kind) => Some(deep::signed_texels(image)),
            None if deep::wanted(import, img, kind) => Some(deep::signed_texels(&img.to_rgba16())),
            _ => deep::linear_texels(import, img),
        };
        let (texture, data_format) = match halves {
            Some(texels) => {
                let texture = deep::upload(gpu, path_str, ((width, height), &texels), levels);
                (texture, deep::DEEP_FORMAT)
            }
            None => (
                upload(gpu, path_str, &img.to_rgba8(), (levels, srgb)),
                DATA_FORMAT,
            ),
        };
        self.finish_image(path_str, (texture, data_format), import, kind)
    }

    /// Once its first level is whole.
    pub(super) fn finish_image(
        &self,
        path: &str,
        texture: (wgpu::Texture, wgpu::TextureFormat),
        import: &TextureSettings,
        kind: TextureKind,
    ) -> GpuTexture {
        let mips = MipSettings::for_map(import, kind).kind;
        self.mip_generator
            .generate(&self.device, &self.queue, &texture.0, mips);
        Self::finalize_texture(
            &self.device,
            &self.texture_layout,
            texture,
            (sampler(&self.device, import), import.filter_mode),
            Some(path),
        )
    }
}

/// `texture` with what its file says of it.
pub(super) fn described(texture: GpuTexture, kind: TextureKind, from: &Decoded) -> GpuTexture {
    let Decoded { import, loaded } = from;
    let mips = import
        .stream_mipmaps
        .then(|| super::streaming::Mips::of(&texture.texture, kind));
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

pub(crate) struct Decoded {
    pub(super) import: TextureSettings,
    pub(super) loaded: texture_import::Loaded,
}

impl Decoded {
    /// What the read handed over: a compressed cache's levels, or a source decoded whole.
    pub(crate) fn texel_bytes(&self) -> u64 {
        match &self.loaded.texels {
            Texels::Blocks(b) => b.levels.iter().map(|l| l.len() as u64).sum(),
            Texels::Image(img) => img.as_bytes().len() as u64,
        }
    }
}

pub(crate) fn decode(map: &MapRef, kind: TextureKind, features: wgpu::Features) -> Option<Decoded> {
    decode_skipping(map, kind, features, 0)
}

pub(crate) fn decode_skipping(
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
