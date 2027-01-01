use super::compressed::level_bytes;
use super::TextureKind;

/// Which of a streamed texture's levels are resident.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mips {
    pub full_size: (u32, u32),
    pub full: u32,
    pub dropped: u32,
    pub most: u32,
    pub kind: TextureKind,
}

impl Mips {
    pub fn of(texture: &wgpu::Texture, kind: TextureKind) -> Option<Self> {
        let (size, full) = (texture.size(), texture.mip_level_count());
        let most = match texture.format().block_dimensions() {
            (1, 1) => full - 1,
            _ => rusty_asset::texture_import::max_skip(size.width, size.height, full),
        };
        (most > 0).then_some(Self {
            full_size: (size.width, size.height),
            full,
            dropped: 0,
            most,
            kind,
        })
    }

    /// Each level's bytes in the file's chain, mip 0 first.
    pub fn level_bytes(&self, format: wgpu::TextureFormat) -> Vec<u64> {
        let size = super::extent(self.full_size.0, self.full_size.1);
        let at = |mip| size.mip_level_size(mip, wgpu::TextureDimension::D2);
        (0..self.full)
            .map(|mip| level_bytes(format, at(mip)))
            .collect()
    }

    /// With `by` more of its top levels left out.
    pub fn dropping(self, by: u32) -> Self {
        Self {
            dropped: self.dropped + by,
            ..self
        }
    }
}
