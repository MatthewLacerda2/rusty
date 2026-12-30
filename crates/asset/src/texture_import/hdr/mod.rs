//! A float image (`.hdr`, `.exr`) is linear radiance, whatever its settings' sRGB says. It is read
//! cleaned (no NaN, no negative, at most the half float's largest) and opaque: BC6H holds no alpha.

use std::io::{BufRead, Seek};
use std::path::Path;

use block_compression::CompressionVariant;
use glam::Vec3;
use image::imageops::{resize, FilterType};
use image::{ColorType, DynamicImage, ImageReader, Rgb32FImage, Rgba32FImage, RgbaImage};

use super::encode::BlockFormat;
use super::shrink::{half, to_bytes};
use super::{format_of, TextureKind, TextureSettings};
use crate::lightmap_page::{bc6h_rect, clean};

/// `image`'s `resize` clamps floats to 0..1, so they are resized under it. A power of two, so
/// scaling there and back is exact.
const TO_UNIT: f32 = 1.0 / 65536.0;

pub fn is_hdr(color: ColorType) -> bool {
    matches!(color, ColorType::Rgb32F | ColorType::Rgba32F)
}

pub(super) fn format_for(settings: &TextureSettings, color: ColorType) -> Option<BlockFormat> {
    match format_of(settings)? {
        BlockFormat::Bc7 if is_hdr(color) => Some(BlockFormat::Bc6h),
        format => Some(format),
    }
}

/// How every reader decodes a file that is drawn.
pub fn decoded(source: &Path) -> image::ImageResult<DynamicImage> {
    decode(super::open(source)?)
}

pub(super) fn decode<R: BufRead + Seek>(
    reader: ImageReader<R>,
) -> image::ImageResult<DynamicImage> {
    let image = reader.decode()?;
    if !is_hdr(image.color()) {
        return Ok(image);
    }
    if image.width() == 0 || image.height() == 0 {
        let empty = std::io::Error::new(std::io::ErrorKind::InvalidData, "the image is empty");
        return Err(empty.into());
    }
    let mut floats = image.into_rgb32f();
    for channel in floats.iter_mut() {
        *channel = clean(*channel);
    }
    Ok(DynamicImage::ImageRgb32F(floats))
}

/// For a reader that holds 8 bits: radiance above 1 is lost, and as a colour takes the sRGB curve
/// an 8-bit colour file has.
pub fn to_rgba8(image: &DynamicImage, kind: TextureKind) -> RgbaImage {
    match is_hdr(image.color()) && kind.is_colour() {
        true => to_bytes(&image.to_rgba32f(), kind),
        false => image.to_rgba8(),
    }
}

pub(super) fn fit(image: &DynamicImage, (w, h): (u32, u32)) -> DynamicImage {
    let mut small = resize(&to_unit(&image.to_rgb32f()), w, h, FilterType::Triangle);
    for channel in small.iter_mut() {
        *channel /= TO_UNIT;
    }
    DynamicImage::ImageRgba32F(small).into_rgb32f().into()
}

fn to_unit(image: &Rgb32FImage) -> Rgba32FImage {
    Rgba32FImage::from_fn(image.width(), image.height(), |x, y| {
        let [r, g, b] = image.get_pixel(x, y).0.map(|v| v * TO_UNIT);
        image::Rgba([r, g, b, 1.0])
    })
}

/// `count` levels, largest first.
pub(super) fn encode(
    image: &DynamicImage,
    variant: CompressionVariant,
    count: u32,
    threads: usize,
) -> Vec<Vec<u8>> {
    let mut working = to_unit(&image.to_rgb32f());
    let mut levels = Vec::with_capacity(count as usize);
    loop {
        let texel = |x: u32, y: u32| {
            let [r, g, b, _] = working.get_pixel(x, y).0;
            Vec3::new(r, g, b) / TO_UNIT
        };
        levels.push(bc6h_rect(variant, working.dimensions(), texel, threads));
        if levels.len() >= count as usize {
            return levels;
        }
        working = half(&working);
    }
}

#[cfg(test)]
mod damaged_tests;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod tests;
