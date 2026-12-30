use std::path::Path;

use block_compression::decode::decompress_blocks_as_rgba8;
use block_compression::{BC7Settings, CompressionVariant};
use glam::Vec3;

use super::{imported_size, is_linear, load_skipping, to_rgba8, BlockFormat, Compressed, Texels};
use super::{TextureKind, TextureSettings};
use rusty_core::color::srgb_to_linear;

/// Texels a side, at most.
const EDGE: u32 = 64;

/// A colour map made small, its texels linear and row-major.
#[derive(Clone, Debug, PartialEq)]
pub struct Thumb {
    pub size: (u32, u32),
    pub texels: Vec<Vec3>,
}

/// From the import cache's small levels where it holds them, so a large map costs no decode.
pub fn thumb(source: &Path, settings: &TextureSettings) -> Option<Thumb> {
    let (_, (w, h)) = imported_size(source, settings)?;
    let skip = (w.max(h) / EDGE).checked_ilog2().unwrap_or(0);
    let read = |compress| load_skipping(source, settings, TextureKind::Colour, compress, skip);
    let whole = |image| whole(image, TextureKind::Colour.reading(settings));
    let (size, bytes) = match read(true)?.texels {
        Texels::Blocks(blocks) if blocks.format == BlockFormat::Bc7 => unpacked(&blocks)?,
        Texels::Blocks(_) => match read(false)?.texels {
            Texels::Image(image) => whole(&image),
            Texels::Blocks(_) => return None,
        },
        Texels::Image(image) => whole(&image),
    };
    let linear = is_linear(settings);
    let table: [f32; 256] = std::array::from_fn(|b| match linear {
        true => b as f32 / 255.0,
        false => srgb_to_linear(b as u8),
    });
    shrunk(size, &bytes, &table)
}

type Bytes = ((u32, u32), Vec<u8>);

fn whole(image: &image::DynamicImage, kind: TextureKind) -> Bytes {
    let size = (image.width(), image.height());
    (size, to_rgba8(image, kind).into_raw())
}

fn unpacked(blocks: &Compressed) -> Option<Bytes> {
    let (w, h) = (blocks.width, blocks.height);
    let level = blocks.levels.first()?;
    if w == 0 || h == 0 || w % 4 != 0 || h % 4 != 0 || level.len() < (w * h) as usize {
        return None;
    }
    let mut bytes = vec![0; (w * h * 4) as usize];
    let variant = CompressionVariant::BC7(BC7Settings::alpha_basic());
    decompress_blocks_as_rgba8(variant, w, h, level, &mut bytes);
    Some(((w, h), bytes))
}

fn shrunk((w, h): (u32, u32), bytes: &[u8], table: &[f32; 256]) -> Option<Thumb> {
    if w == 0 || h == 0 {
        return None;
    }
    let size = (w.min(EDGE), h.min(EDGE));
    let mut sums = vec![(Vec3::ZERO, 0.0); (size.0 * size.1) as usize];
    let place =
        |i: u32, from: u32, to: u32| (u64::from(i) * u64::from(to) / u64::from(from)) as u32;
    for (i, texel) in (0u32..).zip(bytes.chunks_exact(4)) {
        let (x, y) = (place(i % w, w, size.0), place(i / w, h, size.1));
        let sum = &mut sums[(y * size.0 + x) as usize];
        sum.0 += Vec3::from_slice(&[texel[0], texel[1], texel[2]].map(|b| table[usize::from(b)]));
        sum.1 += 1.0;
    }
    let texels = sums.into_iter().map(|(sum, n)| sum / f32::max(n, 1.0));
    Some(Thumb {
        size,
        texels: texels.collect(),
    })
}

impl Thumb {
    /// Bilinear and repeating, as a ground's map tiles.
    pub fn at(&self, u: f32, v: f32) -> Vec3 {
        let (w, h) = self.size;
        let place = |t: f32, n: u32| {
            let at = t.rem_euclid(1.0) * n as f32 - 0.5;
            let low = at.floor();
            let wrap = |i: f32| (i as i32).rem_euclid(n as i32) as u32;
            (wrap(low), wrap(low + 1.0), at - low)
        };
        let ((x0, x1, fx), (y0, y1, fy)) = (place(u, w), place(v, h));
        let texel = |x: u32, y: u32| self.texels[(y * w + x) as usize];
        let row = |y| texel(x0, y).lerp(texel(x1, y), fx);
        row(y0).lerp(row(y1), fy)
    }

    pub fn mean(&self) -> Vec3 {
        self.texels.iter().sum::<Vec3>() / self.texels.len().max(1) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    fn halves(name: &str, edge: u32) -> std::path::PathBuf {
        let file = rusty_test_support::temp::dir().join(name);
        let half = |x, _| {
            Rgb(if x < edge / 2 {
                [255, 0, 0]
            } else {
                [0, 0, 188]
            })
        };
        RgbImage::from_fn(edge, edge, half).save(&file).unwrap();
        file
    }

    #[test]
    fn a_map_is_read_small_linear_and_repeating() {
        let thumb = thumb(&halves("thumb.png", 256), &TextureSettings::default()).unwrap();
        assert_eq!(thumb.size, (EDGE, EDGE));
        assert_eq!(thumb.at(0.25, 0.5), Vec3::X);
        let blue = thumb.at(-0.25, 7.5);
        assert!((blue.z - 0.503).abs() < 0.01 && blue.x == 0.0, "{blue}");
        assert!((thumb.at(0.0, 0.0).x - 0.5).abs() < 1e-4, "across its edge");
        assert!((thumb.mean().x - 0.5).abs() < 1e-4);
    }

    #[test]
    fn a_file_that_is_no_image_reads_as_none() {
        let file = rusty_test_support::temp::dir().join("thumb_broken.png");
        std::fs::write(&file, b"\x89PNG cut short").unwrap();
        assert_eq!(thumb(&file, &TextureSettings::default()), None);
    }
}
