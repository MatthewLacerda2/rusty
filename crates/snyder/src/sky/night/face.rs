use glam::{DVec2, DVec3};

use crate::ops::generators::noise::signed_fbm;
use crate::sky::air::DISC_RADIUS;
use crate::sky::Moon;

/// How bright each point of the moon's near side is, over the sun's face.
pub struct Face {
    /// Across the disc: to its lit edge, then square to it.
    lit: [DVec3; 2],
    /// To the moon's own east and north.
    map: [DVec3; 2],
    /// Toward the sun: along `lit[0]`, and to the eye.
    sun: DVec2,
    sunlit: f64,
    earthshine: f64,
}

/// A new moon's face over a full one's.
const EARTHSHINE: f64 = 1e-4;

/// Over a full moon's face: a new one's light would all come from a hair's breadth.
const BRIGHTEST: f64 = 1.3;

/// Longitude, latitude and radius in degrees: a hint, not a map.
const SEAS: [[f64; 3]; 14] = [
    [-16.0, 33.0, 18.0],
    [18.0, 28.0, 11.0],
    [31.0, 8.0, 14.0],
    [59.0, 17.0, 8.0],
    [51.0, -8.0, 11.0],
    [35.0, -15.0, 6.0],
    [-17.0, -21.0, 11.0],
    [-39.0, -24.0, 7.0],
    [-57.0, 18.0, 17.0],
    [-50.0, 38.0, 12.0],
    [-45.0, -2.0, 14.0],
    [-23.0, -10.0, 9.0],
    [4.0, 13.0, 5.0],
    [0.0, 56.0, 6.0],
];
const SEA_DEPTH: f64 = 0.45;

impl Face {
    pub fn new(moon: &Moon, north: DVec3) -> Self {
        let toward = moon.direction;
        let north = north
            .reject_from_normalized(toward)
            .normalize_or(toward.any_orthonormal_vector());
        let to_eye = (2.0 * moon.illuminated - 1.0).clamp(-1.0, 1.0);
        let mut face = Self {
            lit: [moon.lit_side, toward.cross(moon.lit_side)],
            map: [toward.cross(north), north],
            sun: DVec2::new((1.0 - to_eye * to_eye).sqrt(), to_eye),
            sunlit: 1.0,
            earthshine: 0.0,
        };
        let [lit, whole] = face.means();
        let full = Moon::full() / whole;
        face.earthshine = EARTHSHINE * full * (1.0 - moon.illuminated);
        let left = (moon.strength - face.earthshine * whole).max(0.0);
        face.sunlit = (left / lit.max(1e-12)).min(BRIGHTEST * full);
        face
    }

    /// Sunlit, and of all its ground.
    fn means(&self) -> [f64; 2] {
        const SIDE: usize = 128;
        let step = |i: usize| (i as f64 + 0.5) / SIDE as f64 * 2.0 - 1.0;
        let (mut sum, mut count) = (DVec2::ZERO, 0.0);
        for (i, j) in (0..SIDE).flat_map(|i| (0..SIDE).map(move |j| (i, j))) {
            let at = DVec2::new(step(i), step(j));
            if at.length_squared() < 1.0 {
                let ground = self.ground(at);
                sum += DVec2::new(ground * self.sunlight(at), ground);
                count += 1.0;
            }
        }
        (sum / count).to_array()
    }

    pub fn shade(&self, view: DVec3) -> f64 {
        let at = DVec2::from(self.lit.map(|side| view.dot(side))) / DISC_RADIUS.sin();
        self.ground(at) * (self.sunlit * self.sunlight(at) + self.earthshine)
    }

    /// Lommel and Seeliger's law: a full moon is as bright at its edge as in its middle.
    fn sunlight(&self, at: DVec2) -> f64 {
        let to_eye = (1.0 - at.length_squared()).max(1e-6).sqrt();
        let to_sun = (at.x * self.sun.x + to_eye * self.sun.y).max(0.0);
        2.0 * to_sun / (to_sun + to_eye)
    }

    fn ground(&self, at: DVec2) -> f64 {
        let across = self.lit[0] * at.x + self.lit[1] * at.y;
        let [east, north] = self.map.map(|side| across.dot(side));
        let point = DVec3::new(east, north, (1.0 - at.length_squared()).max(0.0).sqrt());
        let rough = |period, octaves, seed| {
            let (u, v) = (east as f32 / 4.0 + 0.5, north as f32 / 4.0 + 0.5);
            f64::from(signed_fbm(u, v, period, octaves, seed))
        };
        let shore = 1.0 + 0.5 * rough(12.0, 3, 0x6d61);
        let sea = SEAS.iter().map(|&[longitude, latitude, radius]| {
            let (sin, cos) = longitude.to_radians().sin_cos();
            let (up, level) = latitude.to_radians().sin_cos();
            let middle = DVec3::new(level * sin, up, level * cos);
            let far = point.distance(middle) / (radius.to_radians() * shore);
            ((1.2 - far) / 0.4).clamp(0.0, 1.0)
        });
        (1.0 + 0.15 * rough(24.0, 4, 0x7269)) * (1.0 - SEA_DEPTH * sea.fold(0.0, f64::max))
    }
}
