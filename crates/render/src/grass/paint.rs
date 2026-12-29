//! The ground's own colour, which a clump's root takes.

use std::ops::Range;
use std::sync::Arc;

use glam::Vec3;

use rusty_asset::texture_import::{thumb, Thumb};
use rusty_asset::{sidecar, MapRef};
use rusty_components::{MaterialAsset, UvMapping};
use rusty_scene::rules::material::uv_st;

use super::maps::Maps;
use super::surface::Corner;

pub(super) type Colours = Maps<Thumb>;

/// By run of the mesh's indices.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Paint(Vec<(Range<u32>, Coat)>);

#[derive(Clone, Debug)]
pub(super) struct Coat {
    tint: Vec3,
    vertex_colors: bool,
    map: Option<Arc<Thumb>>,
    /// `None` under a world mapping, which gives the map's mean: a clump's colour never hangs on
    /// where its ground stands.
    st: Option<[f32; 4]>,
}

/// The same map, not one of the same texels: a file read again is a new one.
impl PartialEq for Coat {
    fn eq(&self, other: &Self) -> bool {
        let map = |c: &Self| c.map.as_ref().map(Arc::as_ptr);
        let own = |c: &Self| (c.tint, c.vertex_colors, c.st);
        own(self) == own(other) && map(self) == map(other)
    }
}

impl Paint {
    pub(super) fn of<'a>(
        runs: impl Iterator<Item = (Range<u32>, Option<&'a MaterialAsset>)>,
        colours: &mut Colours,
    ) -> Self {
        Self(runs.map(|(run, m)| (run, Coat::of(m, colours))).collect())
    }

    /// Linear, at a point of the triangle `tri`.
    pub(super) fn at(&self, tri: u32, at: &Corner) -> Vec3 {
        let coat = self.0.iter().find(|(run, _)| run.contains(&(tri * 3)));
        coat.map_or(Vec3::ONE, |(_, coat)| coat.at(at))
    }
}

impl Coat {
    fn of(material: Option<&MaterialAsset>, colours: &mut Colours) -> Self {
        let Some(m) = material else {
            return Self {
                tint: Vec3::ONE,
                vertex_colors: false,
                map: None,
                st: None,
            };
        };
        let read = |map: &MapRef| {
            let file = map.file()?;
            thumb(&file, &sidecar::texture(&file))
        };
        let map = m.base_color_map.as_ref();
        Self {
            tint: Vec3::from_array(m.base_color),
            vertex_colors: m.vertex_colors,
            map: map.and_then(|map| colours.get(map, read)),
            st: (m.uv_mapping == UvMapping::Uv0).then(|| uv_st(m)),
        }
    }

    fn at(&self, at: &Corner) -> Vec3 {
        let tint = match self.vertex_colors {
            true => self.tint * at.colour,
            false => self.tint,
        };
        let Some(map) = &self.map else {
            return tint;
        };
        tint * match self.st {
            Some([sx, sy, ox, oy]) => map.at(at.uv.x * sx + ox, at.uv.y * sy + oy),
            None => map.mean(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;

    fn corner(uv: [f32; 2]) -> Corner {
        Corner {
            at: Vec3::ZERO,
            across: Vec2::ZERO,
            colour: Vec3::new(1.0, 0.5, 1.0),
            normal: Vec3::Y,
            uv: Vec2::from_array(uv),
            lightmap_uv: Vec2::ZERO,
        }
    }

    #[test]
    fn each_run_paints_with_its_material_its_map_laid_as_it_is_drawn() {
        let file = rusty_test_support::temp::dir().join("grass_paint.png");
        let halves = |x, _| image::Rgb([if x < 32 { 255 } else { 0 }; 3]);
        image::RgbImage::from_fn(64, 64, halves)
            .save(&file)
            .unwrap();
        let mapped = MaterialAsset {
            base_color: [0.5, 1.0, 1.0],
            base_color_map: Some(file.to_string_lossy().into_owned().as_str().into()),
            vertex_colors: true,
            ..Default::default()
        };
        let shifted = MaterialAsset {
            offset: [0.5, 0.0],
            ..mapped.clone()
        };
        let planar = MaterialAsset {
            uv_mapping: UvMapping::Planar,
            ..mapped.clone()
        };
        let ignores = MaterialAsset {
            vertex_colors: false,
            ..mapped.clone()
        };
        let materials = [Some(&mapped), Some(&shifted), Some(&planar), Some(&ignores)];
        let runs = (0u32..).step_by(3).map(|at| at..at + 3).zip(materials);
        let mut colours = Colours::default();
        let paint = Paint::of(runs.clone(), &mut colours);
        let at = |tri| paint.at(tri, &corner([0.25, 0.5]));
        let vertex = Vec3::new(1.0, 0.5, 1.0);
        let tint = Vec3::new(0.5, 1.0, 1.0) * vertex;
        assert_eq!(
            [at(0), at(1), at(3), at(9)],
            [tint, Vec3::ZERO, mapped.base_color.into(), Vec3::ONE]
        );
        assert!(at(2).distance(tint * 0.5) < 1e-3, "a world mapping's mean");
        assert_eq!(paint, Paint::of(runs, &mut colours), "read once");
    }
}
