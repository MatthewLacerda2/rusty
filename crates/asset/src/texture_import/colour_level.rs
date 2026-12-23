use block_compression::decode::decompress_blocks_as_rgba8;
use block_compression::{BC7Settings, CompressionVariant};
use glam::Vec3;
use image::RgbaImage;

use super::encode::{compress, BlockFormat};
use rusty_core::color::{linear_to_srgb, srgb_to_linear};

const SRGB: CompressionVariant = CompressionVariant::BC7(BC7Settings::opaque_fast());

/// `edge`² linear texels, row-major, as opaque sRGB BC7. `edge` is a multiple of 4.
pub fn bc7_srgb_level(edge: u32, texels: &[Vec3], threads: usize) -> Vec<u8> {
    let image = RgbaImage::from_fn(edge, edge, |x, y| {
        let texel = texels[(y * edge + x) as usize].to_array();
        let [r, g, b] = texel.map(|c| (linear_to_srgb(c) * 255.0).round() as u8);
        image::Rgba([r, g, b, u8::MAX])
    });
    compress(&image, SRGB, BlockFormat::Bc7, threads)
}

/// A test hook: the stand-in bake's tests read its atlas back, linear.
#[doc(hidden)]
pub fn bc7_srgb_texels(edge: u32, blocks: &[u8]) -> Vec<Vec3> {
    let mut bytes = vec![0; (edge * edge * 4) as usize];
    decompress_blocks_as_rgba8(SRGB, edge, edge, blocks, &mut bytes);
    let texels = bytes.chunks_exact(4);
    texels
        .map(|t| Vec3::new(t[0].into(), t[1].into(), t[2].into()))
        .map(|t| Vec3::from(t.to_array().map(|b| srgb_to_linear(b as u8))))
        .collect()
}
