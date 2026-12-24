use std::collections::BTreeMap;
use std::sync::Arc;

use rusty_asset::texture_import::{load, Texels, TextureKind};
use rusty_asset::{sidecar, MapRef};
use rusty_components::{GrassMask, GrassRendererComponent};

use super::surface::Corner;

/// A mask texture's red.
#[derive(Debug, PartialEq)]
pub(super) struct Red {
    pub size: (u32, u32),
    pub texels: Vec<u8>,
}

/// The share of clumps left standing.
#[derive(Clone, Debug, Default)]
pub(super) enum Mask {
    #[default]
    Whole,
    /// A map it cannot read.
    Nowhere,
    Vertices,
    Map(Arc<Red>),
}

/// The same map, not one of the same texels: a file read again is a new one.
impl PartialEq for Mask {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Map(a), Self::Map(b)) => Arc::ptr_eq(a, b),
            _ => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }
}

impl Mask {
    pub(super) fn at(&self, corner: &Corner) -> f32 {
        match self {
            Self::Whole => 1.0,
            Self::Nowhere => 0.0,
            Self::Vertices => corner.red,
            Self::Map(red) => red.at(corner.across.x, corner.across.y),
        }
    }
}

impl Red {
    /// Bilinear, held at the edges.
    fn at(&self, u: f32, v: f32) -> f32 {
        let (w, h) = self.size;
        let place = |t: f32, n: u32| {
            let at = (t * n as f32 - 0.5).clamp(0.0, (n - 1) as f32);
            (at as u32, (at as u32 + 1).min(n - 1), at.fract())
        };
        let ((x0, x1, fx), (y0, y1, fy)) = (place(u, w), place(v, h));
        let texel = |x: u32, y: u32| f32::from(self.texels[(y * w + x) as usize]) / 255.0;
        let row = |y| texel(x0, y) + (texel(x1, y) - texel(x0, y)) * fx;
        row(y0) + (row(y1) - row(y0)) * fy
    }
}

enum Held {
    Read(Arc<Red>),
    /// `existed`: its file would not decode, so only a write brings it back.
    Failed {
        existed: bool,
    },
}

/// Each map read once, until its file is written or, for a missing one, appears.
#[derive(Default)]
pub(super) struct Masks(BTreeMap<String, Held>);

impl Masks {
    pub(super) fn of(&mut self, grass: &GrassRendererComponent) -> Mask {
        match (grass.mask, &grass.mask_map) {
            (GrassMask::None, _) | (GrassMask::Texture, None) => Mask::Whole,
            (GrassMask::VertexColor, _) => Mask::Vertices,
            (GrassMask::Texture, Some(map)) => self.map(map),
        }
    }

    fn map(&mut self, map: &MapRef) -> Mask {
        let held = self.0.entry(map.as_str().to_owned()).or_insert_with(|| {
            // Before the read: a file landing during it is retried.
            let existed = there(map);
            read(map).map_or_else(
                || {
                    log::warn!(
                        "[Render] a GrassRenderer's mask {map:?} cannot be read: nothing grows"
                    );
                    Held::Failed { existed }
                },
                |red| Held::Read(Arc::new(red)),
            )
        });
        match held {
            Held::Read(red) => Mask::Map(red.clone()),
            Held::Failed { .. } => Mask::Nowhere,
        }
    }

    pub(super) fn forget(&mut self, stale: impl Fn(&str) -> bool) {
        self.0.retain(|map, _| !stale(map));
    }

    /// Hands back the missing maps whose file is there now.
    pub(super) fn retry(&mut self) {
        self.0.retain(|map, held| {
            !matches!(held, Held::Failed { existed: false }) || !there(&MapRef::from(map.as_str()))
        });
    }
}

fn there(map: &MapRef) -> bool {
    map.file().is_some_and(|file| file.exists())
}

fn read(map: &MapRef) -> Option<Red> {
    let file = map.file()?;
    let loaded = load(&file, &sidecar::texture(&file), TextureKind::Mask, false)?;
    let Texels::Image(image) = loaded.texels else {
        return None;
    };
    let size = (image.width(), image.height());
    let texels = image.to_rgba8().pixels().map(|p| p.0[0]).collect();
    (size.0 > 0 && size.1 > 0).then_some(Red { size, texels })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_map_is_read_between_its_texels_and_held_at_its_edges() {
        let red = Red {
            size: (2, 1),
            texels: vec![0, 255],
        };
        assert_eq!(red.at(-1.0, 0.0), 0.0);
        assert_eq!(red.at(0.25, 0.5), 0.0);
        assert_eq!(red.at(0.5, 0.5), 0.5);
        assert_eq!(red.at(2.0, 9.0), 1.0);
    }

    fn masked(name: &str) -> (std::path::PathBuf, String, GrassRendererComponent) {
        let file = rusty_test_support::temp::dir().join(name);
        let _ = std::fs::remove_file(&file);
        let path = file.to_string_lossy().into_owned();
        let grass = GrassRendererComponent {
            mask: GrassMask::Texture,
            mask_map: Some(path.as_str().into()),
            ..Default::default()
        };
        (file, path, grass)
    }

    fn save_white(file: &std::path::Path) {
        let white = image::GrayImage::from_pixel(2, 2, image::Luma([255]));
        white.save(file).unwrap();
    }

    #[test]
    fn a_missing_map_grows_nothing_and_is_read_once_it_appears() {
        let (file, path, grass) = masked("grass_mask.png");
        let mut masks = Masks::default();
        assert_eq!(masks.of(&grass), Mask::Nowhere);
        save_white(&file);
        assert_eq!(masks.of(&grass), Mask::Nowhere, "not looked for each frame");
        masks.retry();
        let read = masks.of(&grass);
        assert!(matches!(read, Mask::Map(_)), "{read:?}");
        masks.retry();
        assert_eq!(masks.of(&grass), read, "one that was read is kept");
        masks.forget(|map| map == path);
        assert_ne!(masks.of(&grass), read, "written again, read again");
    }

    #[test]
    fn a_map_that_cannot_be_decoded_is_read_again_only_when_written() {
        let (file, path, grass) = masked("grass_mask_broken.png");
        std::fs::write(&file, b"\x89PNG cut short").unwrap();
        let mut masks = Masks::default();
        assert_eq!(masks.of(&grass), Mask::Nowhere);
        // Readable now, so a second read would show.
        save_white(&file);
        masks.retry();
        assert_eq!(masks.of(&grass), Mask::Nowhere, "no retry on the beat");
        masks.forget(|map| map == path);
        assert!(matches!(masks.of(&grass), Mask::Map(_)), "written");
    }
}
