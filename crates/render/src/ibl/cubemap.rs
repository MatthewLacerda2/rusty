//! A missing, corrupt or non-BC6H cube is refused with a reason.

use super::ktx2_encode::VK_FORMAT_BC6H_UFLOAT_BLOCK;
use super::reflection_prefilter::source::encode_face;
use super::reflection_probes::MAX_FACE;
use rusty_asset::ktx2::{self, Header, HEADER_LEN};
use rusty_asset::lightmap_page::bc6h_texels;
use rusty_asset::texture_import::blocks_len;

/// Each level packs six faces back-to-back in KTX2 order (+X, -X, +Y, -Y, +Z, -Z).
pub struct CubemapMips {
    pub size: u32,
    pub format: wgpu::TextureFormat,
    pub mips: Vec<Vec<u8>>,
}

pub(crate) const CUBE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Bc6hRgbUfloat;
/// Bytes of one 4×4 BC6H block.
const BLOCK_BYTES: u32 = 16;

// `VkFormat`s of the cubes older bakes wrote.
const VK_FORMAT_R8G8B8A8_UNORM: u32 = 37;
const VK_FORMAT_R8G8B8A8_SRGB: u32 = 43;
const VK_FORMAT_R16G16B16A16_SFLOAT: u32 = 97;

pub(crate) use rusty_asset::ktx2::Refusal;

impl CubemapMips {
    pub(crate) fn decoded(self) -> Self {
        if self.format != CUBE_FORMAT {
            return self;
        }
        let mips = (self.mips.iter().enumerate())
            .map(|(level, bytes)| {
                let edge = (self.size >> level).max(1);
                let face = blocks_len(edge, edge, BLOCK_BYTES);
                (bytes.chunks_exact(face))
                    .flat_map(|blocks| encode_face(&bc6h_texels(edge, blocks)))
                    .collect()
            })
            .collect();
        Self {
            format: wgpu::TextureFormat::Rgba16Float,
            mips,
            ..self
        }
    }

    pub(crate) fn shape(&self) -> CubeShape {
        CubeShape {
            size: self.size,
            mips: self.mips.len() as u32,
        }
    }
}

pub fn parse_ktx2_cubemap_mips(bytes: &[u8]) -> Result<CubemapMips, Refusal> {
    let (header, levels) = ktx2::read(bytes)?;
    let shape = cube_shape(&header)?;
    check_faces(shape, levels.iter().map(|level| level.len()))?;
    Ok(CubemapMips {
        size: shape.size,
        format: CUBE_FORMAT,
        mips: levels.into_iter().map(<[u8]>::to_vec).collect(),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CubeShape {
    pub size: u32,
    pub mips: u32,
}

/// Header and level index only, so the probe array budgets a cube without decoding it.
pub(crate) fn read_cube_shape(path: &str) -> Result<CubeShape, Refusal> {
    use std::io::Read;
    let mut file = std::fs::File::open(path).map_err(|_| "it cannot be opened")?;
    let len = file.metadata().map_err(|_| "it cannot be opened")?.len();
    let mut header = [0u8; HEADER_LEN];
    (file.read_exact(&mut header)).map_err(|_| "it is shorter than a KTX2 header")?;
    let header = Header::read(&header)?;
    let shape = cube_shape(&header)?;
    let mut index = vec![0u8; header.index_len()];
    (file.read_exact(&mut index)).map_err(|_| "its level index is cut short")?;
    let ranges = header.level_ranges(&index, len)?;
    check_faces(shape, ranges.iter().map(|range| range.len()))?;
    Ok(shape)
}

pub(crate) fn cube_shape(header: &Header) -> Result<CubeShape, Refusal> {
    let size = header.width;
    let refusal = match header.vk_format {
        VK_FORMAT_R8G8B8A8_UNORM | VK_FORMAT_R8G8B8A8_SRGB => {
            Some("it is an 8-bit cube from before HDR probes; re-bake it")
        }
        VK_FORMAT_R16G16B16A16_SFLOAT => {
            Some("it is an uncompressed cube from before BC6H probes; re-bake it")
        }
        VK_FORMAT_BC6H_UFLOAT_BLOCK => None,
        _ => Some("it is not BC6H"),
    };
    let refusal = if refusal.is_some() {
        refusal
    } else if header.height != size || header.depth != 0 {
        Some("its faces are not square")
    } else if !size.is_multiple_of(4) {
        Some("its faces are not whole 4×4 blocks")
    } else if size > MAX_FACE {
        Some("its faces are larger than a probe bakes")
    } else if header.layers > 1 || header.faces != 6 {
        Some("it is not one cube of six faces")
    } else if header.supercompression != 0 {
        Some("it is supercompressed")
    } else {
        None
    };
    refusal.map_or(
        Ok(CubeShape {
            size,
            mips: header.levels,
        }),
        Err,
    )
}

/// A level under 4×4 holds one padded block per face.
fn check_faces(shape: CubeShape, lens: impl Iterator<Item = usize>) -> Result<(), Refusal> {
    for (level, len) in lens.enumerate() {
        let edge = (shape.size >> level).max(1);
        if len != 6 * blocks_len(edge, edge, BLOCK_BYTES) {
            return Err("a level is not the length of its six faces");
        }
    }
    Ok(())
}

/// Not a `GpuTexture`, whose bind group is the 2D material's: the probe array copies this into
/// a layer.
pub struct CubemapTexture {
    pub texture: wgpu::Texture,
    pub size: u32,
}

#[cfg(test)]
#[path = "cubemap_tests.rs"]
mod cubemap_tests;

#[cfg(test)]
#[path = "cube_shape_tests.rs"]
mod cube_shape_tests;

#[cfg(test)]
#[path = "corrupt_cube_tests.rs"]
mod corrupt_cube_tests;
