//! What a bake, and a plant's shape for rays, read of a texture file.

use std::sync::Arc;

use glam::Vec3;
use rusty_asset::texture_import::decoded;
use rusty_asset::MapRef;

use crate::lightmap::{AlphaMap, Clip, MapEncoding, MapReads};

pub const MAP_READS: MapReads<'static> = MapReads {
    average: &texture_average,
    alpha: &texture_alpha,
    kept: &texture_kept,
};

pub fn texture_alpha(map: &MapRef) -> Option<Arc<AlphaMap>> {
    let file = map.file()?;
    let wrap = rusty_asset::sidecar::texture(&file).wrap_mode;
    let rgba = decoded(&file).ok()?.to_rgba8();
    let alpha = |x, y| rgba.get_pixel(x, y)[3];
    Some(Arc::new(AlphaMap::new(rgba.dimensions(), wrap, alpha)))
}

pub fn texture_average(map: &MapRef, encoding: MapEncoding) -> Option<Vec3> {
    average_where(map, encoding, |_, _| true)
}

pub fn texture_kept(map: &MapRef, encoding: MapEncoding, clip: &Clip) -> Option<Vec3> {
    average_where(map, encoding, |at, size| clip.keeps(at, size))
}

/// Over the texels `keep` takes of an image of a size, `None` where it takes none.
fn average_where(
    map: &MapRef,
    encoding: MapEncoding,
    keep: impl Fn((u32, u32), (u32, u32)) -> bool,
) -> Option<Vec3> {
    let file = map.file()?;
    let image = decoded(&file).ok()?;
    let size = (image.width(), image.height());
    if let Some(floats) = image.as_rgb32f() {
        let kept = floats.enumerate_pixels();
        let kept = kept.filter(|&(x, y, _)| keep((x, y), size));
        return mean(kept.map(|(.., p)| match encoding {
            MapEncoding::Alpha => Vec3::ONE,
            MapEncoding::Colour | MapEncoding::Data => Vec3::from(p.0),
        }));
    }
    let rgba = image.to_rgba8();
    let kept = rgba
        .enumerate_pixels()
        .filter(|&(x, y, _)| keep((x, y), size));
    average_texels(
        kept.map(|(.., p)| match encoding {
            MapEncoding::Alpha => [p[3]; 3],
            MapEncoding::Colour | MapEncoding::Data => [p[0], p[1], p[2]],
        }),
        encoding,
    )
}

fn average_texels(texels: impl Iterator<Item = [u8; 3]>, encoding: MapEncoding) -> Option<Vec3> {
    let read = |b: u8| match encoding {
        MapEncoding::Colour => rusty_core::color::srgb_to_linear(b),
        MapEncoding::Data | MapEncoding::Alpha => f32::from(b) / 255.0,
    };
    mean(texels.map(|rgb| Vec3::from(rgb.map(read))))
}

fn mean(texels: impl Iterator<Item = Vec3>) -> Option<Vec3> {
    let (sum, count) = texels.fold((Vec3::ZERO, 0u32), |(acc, n), texel| (acc + texel, n + 1));
    (count > 0).then(|| sum / count as f32)
}
