use std::rc::Rc;

use super::{compressed, decode, deep, upload_decoded, Decoded, TextureKind, Uploader};
use crate::{GpuTexture, Renderer};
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
        Some(self.upload_texture(map, kind, &decoded).into())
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
        let Some(tex) = decoded.map(|d| self.upload_texture(map, kind, &d).into()) else {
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

    /// What uploads a texture of this renderer's.
    pub(super) fn uploader(&self) -> Uploader<'_> {
        let writes = (&self.queue, &self.staging);
        (&self.device, writes, &self.mip_generator)
    }

    pub(crate) fn upload_texture(
        &self,
        map: &MapRef,
        kind: TextureKind,
        decoded: &Decoded,
    ) -> GpuTexture {
        upload_decoded(self.uploader(), &self.texture_layout, (map, kind), decoded)
    }
}
