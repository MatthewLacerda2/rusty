use glam::DVec3;

use super::face::Face;
use crate::sky::air::{Disc, Patch};
use crate::sky::{Air, Almanac};

/// The moon as it is drawn, adding up to the light it casts.
pub struct MoonDisc<'a> {
    disc: Disc<'a>,
    face: Face,
}

/// The Earth's tilt at J2000: the moon's north is the ecliptic's within 1.6 degrees.
const TILT: f64 = 23.439_f64;

impl<'a> MoonDisc<'a> {
    pub fn new(air: &'a Air, almanac: &Almanac) -> Self {
        let (sin, cos) = TILT.to_radians().sin_cos();
        let north = almanac.stars * DVec3::new(0.0, -sin, cos);
        Self {
            disc: air.disc(almanac.moon.direction, 1.0),
            face: Face::new(&almanac.moon, north),
        }
    }

    pub fn reaches(&self, down: [f64; 2]) -> bool {
        self.disc.reaches(down)
    }

    pub fn over(&self, patch: &Patch) -> DVec3 {
        self.disc.over_shaded(patch, |view| self.face.shade(view))
    }
}
