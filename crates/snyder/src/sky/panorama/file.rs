//! Rows to a file as they are made, a band at a time. Radiance (`.hdr`) is a run of rows, so
//! nothing of it stays in memory; `image` takes the other two whole: twelve bytes a texel for
//! `.exr`, three for `.png`.

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::Path;

use image::codecs::hdr::HdrEncoder;
use image::{ImageBuffer, ImageFormat, Rgb};
use rusty_core::color::linear_to_srgb;

use crate::bands::for_each_row;
use crate::image_buf::{Rgba, Size};
use crate::source::finite;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Format {
    Radiance,
    Exr,
    Png,
}

const BAND: u32 = 64;

impl Format {
    /// By the ending; a path with none becomes an `.hdr`.
    pub fn of(path: &str) -> Result<(Format, String), String> {
        let ending = Path::new(path).extension().map(|e| e.to_ascii_lowercase());
        let format = match ending.as_ref().map(|e| e.to_str()) {
            None if Path::new(path).file_name().is_some() && !path.ends_with(['/', '\\']) => {
                return Ok((Format::Radiance, format!("{path}.hdr")));
            }
            Some(Some("hdr")) => Format::Radiance,
            Some(Some("exr")) => Format::Exr,
            Some(Some("png")) => Format::Png,
            _ => return Err(format!("{path:?} does not end in .hdr, .exr or .png")),
        };
        Ok((format, path.to_string()))
    }

    /// Beside the path first, then renamed: whoever watches it never reads half a sky.
    pub fn write(
        self,
        path: &str,
        size: Size,
        row: impl Fn(u32, &mut [Rgba]) + Sync,
    ) -> Result<(), String> {
        let part = format!("{path}.part");
        let written = match self {
            Format::Radiance => radiance(&part, size, row),
            Format::Exr => {
                let texels = gathered(size, row, |c| c);
                whole::<f32>(texels, size, &part, ImageFormat::OpenExr)
            }
            Format::Png => {
                let byte = |c| (linear_to_srgb(c).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                whole::<u8>(gathered(size, row, byte), size, &part, ImageFormat::Png)
            }
        };
        let kept = written.and_then(|()| std::fs::rename(&part, path).map_err(|e| e.to_string()));
        kept.map_err(|e| {
            // The write's own error is the one to tell.
            std::fs::remove_file(&part).ok();
            format!("cannot write {path}: {e}")
        })?;
        rusty_core::fs::written::note_written(path);
        Ok(())
    }
}

fn each_band(
    size: Size,
    row: impl Fn(u32, &mut [Rgba]) + Sync,
    mut take: impl FnMut(&[Rgba]) -> Result<(), String>,
) -> Result<(), String> {
    let width = size.width as usize;
    let mut texels = vec![[0.0; 4]; width * BAND.min(size.height) as usize];
    for first in (0..size.height).step_by(BAND as usize) {
        let rows = BAND.min(size.height - first) as usize;
        let band = &mut texels[..rows * width];
        for_each_row(band, width, |y, out| {
            row(first + y as u32, out);
            out.iter_mut().for_each(|texel| *texel = finite(*texel));
        });
        take(band)?;
    }
    Ok(())
}

fn radiance(path: &str, size: Size, row: impl Fn(u32, &mut [Rgba]) + Sync) -> Result<(), String> {
    let mut file = BufWriter::new(File::create(path).map_err(|e| e.to_string())?);
    let header = format!(
        "#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {} +X {}\n",
        size.height, size.width
    );
    file.write_all(header.as_bytes())
        .map_err(|e| e.to_string())?;
    each_band(size, row, |band| {
        let texels: Vec<_> = band.iter().map(|&[r, g, b, _]| Rgb([r, g, b])).collect();
        let (width, rows) = (size.width as usize, band.len() / size.width as usize);
        let mut encoded = Vec::new();
        HdrEncoder::new(&mut encoded)
            .encode(&texels, width, rows)
            .map_err(|e| e.to_string())?;
        // An image of its own: its rows follow its header, which ends with its size.
        let ends = format!("-Y {rows} +X {width}\n");
        let start = encoded
            .windows(ends.len())
            .position(|at| at == ends.as_bytes())
            .ok_or("the Radiance encoder wrote no size")?;
        file.write_all(&encoded[start + ends.len()..])
            .map_err(|e| e.to_string())
    })?;
    file.flush().map_err(|e| e.to_string())
}

fn gathered<T>(
    size: Size,
    row: impl Fn(u32, &mut [Rgba]) + Sync,
    channel: impl Fn(f32) -> T,
) -> Result<Vec<T>, String> {
    let mut all = Vec::with_capacity(size.pixels() * 3);
    each_band(size, row, |band| {
        let channels = band.iter().flat_map(|[r, g, b, _]| [*r, *g, *b]);
        all.extend(channels.map(&channel));
        Ok(())
    })?;
    Ok(all)
}

fn whole<T: image::Primitive>(
    texels: Result<Vec<T>, String>,
    size: Size,
    path: &str,
    format: ImageFormat,
) -> Result<(), String>
where
    Rgb<T>: image::PixelWithColorType<Subpixel = T>,
    [T]: image::EncodableLayout,
{
    let image: ImageBuffer<Rgb<T>, _> =
        ImageBuffer::from_raw(size.width, size.height, texels?).ok_or("too few texels")?;
    image
        .save_with_format(path, format)
        .map_err(|e| e.to_string())
}
