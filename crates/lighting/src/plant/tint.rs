use glam::Vec3;

use rusty_asset::MapRef;
use rusty_components::{MaterialAsset, RenderMode};

use crate::lightmap::{Clip, MapEncoding};
use crate::texture_reads::MAP_READS;

/// A base colour map, and the cutoff of a `Cutout` that draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct Tint {
    pub map: MapRef,
    pub cutoff: Option<f32>,
}

impl Tint {
    pub fn of(material: &MaterialAsset) -> Option<Self> {
        let cutout = material.render_mode == RenderMode::Cutout;
        Some(Self {
            map: material.base_color_map.clone()?,
            cutoff: cutout.then_some(material.alpha_cutoff),
        })
    }

    /// Its mean over the texels a `Cutout` leaves; `None` for a map it cannot read.
    pub fn mean(&self) -> Option<Vec3> {
        let clip = self.cutoff.and_then(|cutoff| {
            let map = (MAP_READS.alpha)(&self.map)?;
            Some(Clip { map, cutoff })
        });
        let kept = clip.and_then(|clip| (MAP_READS.kept)(&self.map, MapEncoding::Colour, &clip));
        kept.or_else(|| (MAP_READS.average)(&self.map, MapEncoding::Colour))
    }
}

/// Its base colour, `map` the mean of its [`Tint`].
pub fn tint(material: &MaterialAsset, map: Option<Vec3>) -> Vec3 {
    Vec3::from(material.base_color) * map.unwrap_or(Vec3::ONE)
}
