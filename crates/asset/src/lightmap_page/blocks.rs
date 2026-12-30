use block_compression::decode::decompress_blocks_as_rgba16f;
use block_compression::encode::compress_rgba16;
use block_compression::half::f16;
use block_compression::{BC6HSettings, CompressionVariant};
use glam::Vec3;

use super::{Page, PageFormat};
use crate::texture_import::banded;

/// Very fast holds smooth lightmaps within 5% (`tests`).
const BC6H: CompressionVariant = CompressionVariant::BC6H(BC6HSettings::very_fast());
/// Half float's largest finite value.
pub const BC6H_MAX: f32 = 65504.0;

/// Level `l` is `(edge >> l)`² texels, row-major. `None` when `stop` fires.
pub fn encode_bc6h(
    edge: u32,
    levels: &[Vec<Vec3>],
    threads: usize,
    stop: &dyn Fn() -> bool,
) -> Option<Page> {
    let mut encoded = Vec::with_capacity(levels.len());
    for (l, texels) in levels.iter().enumerate() {
        if stop() {
            return None;
        }
        encoded.push(bc6h_level(edge >> l, texels, threads));
    }
    Some(Page {
        format: PageFormat::Bc6h,
        edge,
        levels: encoded,
    })
}

/// A level under a block (a cube's 2×2 and 1×1 mips) is padded to one 4×4 block
/// by repeating its last row and column, as wgpu stores it. Panics when `edge` is
/// neither under 4 nor a multiple of 4.
pub fn bc6h_level(edge: u32, texels: &[Vec3], threads: usize) -> Vec<u8> {
    let w = edge.max(4);
    assert!(
        w.is_multiple_of(4),
        "a {edge}-texel level is not whole blocks"
    );
    let edge = edge.max(1);
    let at = |x: u32, y: u32| texels[(y * edge + x) as usize];
    bc6h_rect(BC6H, (edge, edge), at, threads)
}

/// Any size but zero, padded as [`bc6h_level`] is.
pub(crate) fn bc6h_rect(
    variant: CompressionVariant,
    (width, height): (u32, u32),
    at: impl Fn(u32, u32) -> Vec3,
    threads: usize,
) -> Vec<u8> {
    let (w, h) = (width.next_multiple_of(4), height.next_multiple_of(4));
    let halves: Vec<f16> = (0..h)
        .flat_map(|y| (0..w).map(move |x| (x.min(width - 1), y.min(height - 1))))
        .flat_map(|(x, y)| {
            let [r, g, b] = at(x, y).to_array().map(|v| f16::from_f32(clean(v)));
            [r, g, b, f16::ONE]
        })
        .collect();
    banded(w, h, 16, threads, |out, rows, row0| {
        let start = (row0 * w * 4) as usize;
        compress_rgba16(variant, &halves[start..], out, w, rows, w * 4);
    })
}

pub fn decode_bc6h(page: &Page, level: usize) -> Vec<Vec3> {
    bc6h_texels(page.edge >> level, &page.levels[level])
}

pub fn bc6h_texels(edge: u32, blocks: &[u8]) -> Vec<Vec3> {
    bc6h_rect_texels((edge.max(1), edge.max(1)), blocks)
}

/// `block_compression` 0.11.0 decodes BC6H wrong: the `f32` decoder overruns, and the
/// half-float one writes RGB into an RGBA-pitched buffer, read as such here.
pub fn bc6h_rect_texels((width, height): (u32, u32), blocks: &[u8]) -> Vec<Vec3> {
    let (w, h) = (width.next_multiple_of(4), height.next_multiple_of(4));
    let pitch = (w * 4) as usize;
    let mut out = vec![f16::ZERO; pitch * h as usize];
    decompress_blocks_as_rgba16f(BC6H, w, h, blocks, &mut out);
    let (width, height) = (width as usize, height as usize);
    let mut texels = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            let at = y * pitch + (x / 4) * 16 + (x % 4) * 3;
            texels.push(Vec3::new(
                out[at].to_f32(),
                out[at + 1].to_f32(),
                out[at + 2].to_f32(),
            ));
        }
    }
    texels
}

pub fn to_rgba16f(texels: &[Vec3]) -> Vec<u8> {
    texels
        .iter()
        .flat_map(|c| {
            let [r, g, b] = c.to_array().map(|v| f16::from_f32(clean(v)));
            [r, g, b, f16::ONE]
        })
        .flat_map(|h| h.to_le_bytes())
        .collect()
}

pub(crate) fn clean(v: f32) -> f32 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(0.0, BC6H_MAX)
    }
}
