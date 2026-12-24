//! Pure settings: the renderer (`render::grass`) works out where a clump stands, never saved.

use rusty_asset::MapRef;
use serde::{Deserialize, Serialize};

/// Clumps a square metre.
pub const MAX_DENSITY: f32 = 100.0;
/// Times the clump mesh's own size.
pub const SIZE_RANGE: (f32, f32) = (0.01, 8.0);
/// Metres.
pub const MAX_DRAW_DISTANCE: f32 = 200.0;
/// Degrees from level.
pub const MAX_SLOPE: f32 = 90.0;

rusty_core::named_enum! {
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub enum GrassMask {
        #[default]
        None = "None",
        Texture = "Texture",
        VertexColor = "VertexColor",
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GrassRendererComponent {
    /// A primitive's name, one made with `Mesh.Create`, or a model reference.
    pub mesh: Option<String>,
    pub material: Option<String>,
    pub density: f32,
    pub seed: u32,
    pub size: f32,
    /// The share of `size` a clump may be larger or smaller by.
    pub size_variation: f32,
    pub max_slope: f32,
    pub mask: GrassMask,
    /// Laid once over the mesh's own x and z extent, whatever its UVs.
    pub mask_map: Option<MapRef>,
    pub draw_distance: f32,
    /// Near the camera only: into the sun's first shadow cascade.
    pub cast_shadows: bool,
}

impl Default for GrassRendererComponent {
    fn default() -> Self {
        Self {
            mesh: None,
            material: None,
            density: 10.0,
            seed: 1,
            size: 1.0,
            size_variation: 0.3,
            max_slope: 45.0,
            mask: GrassMask::None,
            mask_map: None,
            draw_distance: 40.0,
            cast_shadows: false,
        }
    }
}

fn held(v: f32, (low, high): (f32, f32), or: f32) -> f32 {
    match v.is_nan() {
        true => or,
        false => v.clamp(low, high),
    }
}

impl GrassRendererComponent {
    /// Every number in its range, so a malformed file still draws.
    pub fn sanitized(&self) -> Self {
        let d = Self::default();
        Self {
            density: held(self.density, (0.0, MAX_DENSITY), d.density),
            size: held(self.size, SIZE_RANGE, d.size),
            size_variation: held(self.size_variation, (0.0, 1.0), d.size_variation),
            max_slope: held(self.max_slope, (0.0, MAX_SLOPE), d.max_slope),
            draw_distance: held(
                self.draw_distance,
                (0.0, MAX_DRAW_DISTANCE),
                d.draw_distance,
            ),
            ..self.clone()
        }
    }
}

impl crate::FirstClass for GrassRendererComponent {
    const NAME: &'static str = "GrassRenderer";
    const ALIASES: &'static [&'static str] = &["grass"];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_malformed_file_is_held_to_the_ranges() {
        let wild = GrassRendererComponent {
            density: f32::INFINITY,
            size: -3.0,
            size_variation: 7.0,
            max_slope: f32::NAN,
            draw_distance: 1e9,
            ..Default::default()
        };
        let held = wild.sanitized();
        assert_eq!(held.density, MAX_DENSITY);
        assert_eq!(held.size, SIZE_RANGE.0);
        assert_eq!(held.size_variation, 1.0);
        assert_eq!(held.max_slope, 45.0, "NaN reads as the default");
        assert_eq!(held.draw_distance, MAX_DRAW_DISTANCE);
        let fine = GrassRendererComponent::default();
        assert_eq!(fine.sanitized(), fine);
    }
}
