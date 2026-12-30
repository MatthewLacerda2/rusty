//! Rows to a file as they are made, a band at a time. Radiance (`.hdr`) is a run of rows, so
//! nothing of it stays in memory; `image` takes the other two whole: twelve bytes a texel for
//! `.exr`, three for `.png`.

use std::io::{self, Seek, Write};
use std::path::Path;

use image::codecs::hdr::HdrEncoder;
use image::{ImageBuffer, ImageFormat, Rgb};
use rusty_core::color::linear_to_srgb;
use rusty_core::fs::{write_atomic_with, written::note_written};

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

    pub fn write(
        self,
        path: &str,
        size: Size,
        row: impl Fn(u32, &mut [Rgba]) + Sync,
    ) -> Result<(), String> {
        write_atomic_with(Path::new(path), |file| match self {
            Format::Radiance => radiance(file, size, row),
            Format::Exr => whole(
                file,
                gathered(size, row, |c| c)?,
                size,
                ImageFormat::OpenExr,
            ),
            Format::Png => {
                let byte = |c| (linear_to_srgb(c).clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
                whole(file, gathered(size, row, byte)?, size, ImageFormat::Png)
            }
        })
        .map_err(|e| format!("cannot write {path}: {e}"))?;
        note_written(path);
        Ok(())
    }
}

fn each_band(
    size: Size,
    row: impl Fn(u32, &mut [Rgba]) + Sync,
    mut take: impl FnMut(&[Rgba]) -> io::Result<()>,
) -> io::Result<()> {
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

fn radiance(
    file: &mut impl Write,
    size: Size,
    row: impl Fn(u32, &mut [Rgba]) + Sync,
) -> io::Result<()> {
    let (width, height) = (size.width as usize, size.height);
    write!(
        file,
        "#?RADIANCE\nFORMAT=32-bit_rle_rgbe\n\n-Y {height} +X {width}\n"
    )?;
    each_band(size, row, |band| {
        let texels: Vec<_> = band.iter().map(|&[r, g, b, _]| Rgb([r, g, b])).collect();
        let rows = band.len() / width;
        let mut encoded = Vec::new();
        HdrEncoder::new(&mut encoded)
            .encode(&texels, width, rows)
            .map_err(io::Error::other)?;
        // An image of its own: its rows follow its header, which ends with its size.
        let ends = format!("-Y {rows} +X {width}\n");
        let start = encoded
            .windows(ends.len())
            .position(|at| at == ends.as_bytes())
            .ok_or_else(|| io::Error::other("the Radiance encoder wrote no size"))?;
        file.write_all(&encoded[start + ends.len()..])
    })
}

fn gathered<T>(
    size: Size,
    row: impl Fn(u32, &mut [Rgba]) + Sync,
    channel: impl Fn(f32) -> T,
) -> io::Result<Vec<T>> {
    let mut all = Vec::with_capacity(size.pixels() * 3);
    each_band(size, row, |band| {
        let channels = band.iter().flat_map(|[r, g, b, _]| [*r, *g, *b]);
        all.extend(channels.map(&channel));
        Ok(())
    })?;
    Ok(all)
}

fn whole<T: image::Primitive>(
    file: &mut (impl Write + Seek),
    texels: Vec<T>,
    size: Size,
    format: ImageFormat,
) -> io::Result<()>
where
    Rgb<T>: image::PixelWithColorType<Subpixel = T>,
    [T]: image::EncodableLayout,
{
    let image: ImageBuffer<Rgb<T>, _> = ImageBuffer::from_raw(size.width, size.height, texels)
        .ok_or_else(|| io::Error::other("too few texels"))?;
    image.write_to(file, format).map_err(io::Error::other)
}
