//! The *Lights* module: some `Cpu` particles carry a point light, settled at birth. Only that
//! flag is kept; the lights are worked out from the particles when drawn.

use glam::Vec3;
use serde::{Deserialize, Serialize};

use super::{Particle, ParticleEmitterComponent};

/// The most lights one emitter may be set to carry.
pub const PARTICLE_LIGHTS_MAX: u32 = 256;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParticleLights {
    pub enabled: bool,
    /// Share of births, `0..=1`.
    pub ratio: f32,
    /// Cap on live carriers.
    pub max_lights: u32,
    /// Times the particle's alpha.
    pub intensity: f32,
    /// Metres of reach per unit of the particle's size.
    pub range: f32,
}

impl Default for ParticleLights {
    fn default() -> Self {
        Self {
            enabled: false,
            ratio: 1.0,
            max_lights: 8,
            intensity: 1.0,
            range: 10.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParticleLight {
    pub position: Vec3,
    pub color: [f32; 3],
    pub intensity: f32,
    pub range: f32,
}

impl ParticleEmitterComponent {
    pub(super) fn light_carriers(&self) -> u32 {
        if !self.lights.enabled {
            return 0;
        }
        let carriers = self.runtime.particles.iter().filter(|p| p.light);
        carriers.count() as u32
    }

    /// Draws only with the module on: an emitter without it keeps its stream.
    pub(super) fn draw_light(&mut self) -> bool {
        self.lights.enabled && self.runtime.rng.value() < f64::from(self.lights.ratio)
    }

    /// Oldest first, at most `max_lights`; none on `Gpu`, or from a faded or empty carrier.
    pub fn particle_lights(&self) -> impl Iterator<Item = ParticleLight> + '_ {
        let on = self.lights.enabled && !self.on_gpu();
        let carriers = self.runtime.particles.iter().filter(|p| p.light);
        carriers
            .take(if on {
                self.lights.max_lights as usize
            } else {
                0
            })
            .filter_map(|p| self.light_of(p))
    }

    fn light_of(&self, p: &Particle) -> Option<ParticleLight> {
        let [r, g, b, a] = self.color_of(p);
        let color = [r.max(0.0), g.max(0.0), b.max(0.0)];
        let intensity = self.lights.intensity * a;
        let range = self.lights.range * self.size_of(p);
        let shines = |v: f32| v.is_finite() && v > 0.0;
        let lit = color.iter().any(|&c| shines(c)) && color.iter().all(|c| c.is_finite());
        (lit && shines(intensity) && shines(range) && p.position.is_finite()).then_some(
            ParticleLight {
                position: p.position,
                color,
                intensity,
                range,
            },
        )
    }
}

#[cfg(test)]
#[path = "lights_tests.rs"]
mod tests;
