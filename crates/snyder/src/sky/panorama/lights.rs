use glam::{DVec3, Vec3};
use serde::{Deserialize, Serialize};

use crate::sky::{Air, Moon};

/// What a bake returns and `Lighting.ApplySky` takes: plain values that a JSON file keeps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sky {
    pub path: String,
    /// The one to light the scene with.
    pub light: Body,
    pub sun: BodyLight,
    pub moon: MoonLight,
    /// What the panorama, both lights and the horizon were multiplied by.
    #[serde(default = "true_to_scale")]
    pub gain: f32,
    /// The sky's mean just over the horizon, linear: a fog's colour.
    pub horizon: Vec3,
}

fn true_to_scale() -> f32 {
    1.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Body {
    Sun,
    Moon,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BodyLight {
    /// A unit vector to the body, once it has set too.
    pub toward: Vec3,
    /// World Euler degrees for a directional light, which shines along its -Z. Never from
    /// under the horizon, which an altitude lowers under level.
    pub rotation: Vec3,
    pub color: Vec3,
    pub intensity: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MoonLight {
    #[serde(flatten)]
    pub light: BodyLight,
    /// The lit share of its face: 0 new, 1 full.
    pub phase: f32,
}

impl Sky {
    pub fn lit_by(&self) -> &BodyLight {
        match self.light {
            Body::Sun => &self.sun,
            Body::Moon => &self.moon.light,
        }
    }
}

impl BodyLight {
    pub(super) fn new(air: &Air, toward: DVec3, strength: f64, gain: f64) -> Self {
        let ground = air.ground_light(toward, strength * gain);
        let horizon = -air.dip().to_degrees();
        let height = toward.y.clamp(-1.0, 1.0).asin().to_degrees();
        let yaw = toward.x.atan2(toward.z).to_degrees();
        Self {
            toward: toward.as_vec3(),
            rotation: DVec3::new(-height.max(horizon), yaw, 0.0).as_vec3(),
            color: ground.color,
            intensity: ground.intensity,
        }
    }
}

impl MoonLight {
    pub(super) fn new(air: &Air, moon: &Moon, gain: f64) -> Self {
        Self {
            light: BodyLight::new(air, moon.direction, moon.strength, gain),
            phase: moon.illuminated as f32,
        }
    }
}

const BEARINGS: u32 = 64;

/// The mean of `sky` around the horizon.
pub(super) fn horizon(air: &Air, sky: impl Fn(DVec3) -> Vec3) -> Vec3 {
    let up = 0.5_f64.to_radians() - air.dip();
    let round = (0..BEARINGS).map(|i| f64::from(i) / f64::from(BEARINGS) * std::f64::consts::TAU);
    let whole: Vec3 = round
        .map(|round| {
            sky(DVec3::new(
                round.cos() * up.cos(),
                up.sin(),
                round.sin() * up.cos(),
            ))
        })
        .sum();
    whole / BEARINGS as f32
}
