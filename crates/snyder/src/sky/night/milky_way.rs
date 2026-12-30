use std::f64::consts::TAU;

use glam::{DMat3, DVec3};

use crate::ops::generators::noise::signed_fbm;

/// The IAU's, at J2000: right ascension and declination.
const POLE: [f64; 2] = [192.859_48, 27.128_25];
const CENTRE: [f64; 2] = [266.405_1, -28.936_17];

/// The plane's: 21 magnitudes to a square arcsecond.
const PLANE: f64 = 5.1e-9;
const STARLIGHT: DVec3 = DVec3::new(1.08, 0.98, 0.90);
const REDDENING: DVec3 = DVec3::new(0.8, 1.0, 1.3);

/// The stars too faint to draw, broken by noise into clouds and lanes of dust.
pub struct MilkyWay {
    /// From the engine's axes to the galaxy's: X to its centre, Z to its pole.
    turn: DMat3,
    seed: u64,
}

/// J2000's equator to the galaxy.
pub fn galactic() -> DMat3 {
    let [pole, centre] = [POLE, CENTRE].map(|[ra, dec]| {
        let (sin_ra, cos_ra) = f64::to_radians(ra).sin_cos();
        let (sin_dec, cos_dec) = f64::to_radians(dec).sin_cos();
        DVec3::new(cos_dec * cos_ra, cos_dec * sin_ra, sin_dec)
    });
    let centre = centre.reject_from_normalized(pole).normalize();
    DMat3::from_cols(centre, pole.cross(centre), pole).transpose()
}

impl MilkyWay {
    /// `stars` turns a J2000 direction into the engine's.
    pub fn new(stars: DMat3, seed: u64) -> Self {
        Self {
            turn: galactic() * stars.transpose(),
            seed,
        }
    }

    /// Above the air. Refraction, half a degree at the horizon, is left out.
    pub fn radiance(&self, view: DVec3) -> DVec3 {
        let [x, y, z] = (self.turn * view).to_array();
        let (along, across) = (y.atan2(x), z.clamp(-1.0, 1.0).asin());
        // Longitude goes once round the noise's tile, and latitude at the same scale.
        let noise = |period: f32, octaves, salt| {
            let (u, v) = (along / TAU, across / TAU);
            f64::from(signed_fbm(
                u as f32,
                v as f32,
                period,
                octaves,
                self.seed ^ salt,
            ))
        };
        let inward = ((1.0 + along.cos()) / 2.0).powi(3);
        let out = |width: f64| (across / width.to_radians()).powi(2);
        let band = (0.35 + 0.9 * inward) * (0.8 * (-out(6.0)).exp() + 0.2 * (-out(18.0)).exp());
        let bulge = 2.2 * (-out(8.0) - (along / 0.24).powi(2)).exp();
        let clouds = (2.6 * noise(32.0, 6, 0x6d57)).exp();
        // The rift wanders off the plane; lanes are where a noise is near zero.
        let wander = 9.0 * noise(12.0, 3, 0x7269);
        let rift = (-((across.to_degrees() - wander) / 4.0).powi(2)).exp();
        let lanes = (1.0 - 5.0 * noise(28.0, 6, 0x6475).abs()).max(0.0);
        let patches = (0.3 + 2.5 * noise(20.0, 6, 0x7061)).max(0.0);
        let dust = rift * (0.3 + 0.7 * inward) * (1.4 * lanes + 2.6 * patches);
        STARLIGHT * (REDDENING * -dust).exp() * (band + bulge) * clouds * PLANE
    }
}
