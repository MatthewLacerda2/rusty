use rusty_components::particle::{ParticleLights, PARTICLE_LIGHTS_MAX};
use rusty_components::ParticleEmitterComponent;
use rusty_scene::rules::sanitize::{clamped, non_negative};

use super::simulation::Dishonoured;

/// The ratio is clamped to `0..=1`, the cap to [`PARTICLE_LIGHTS_MAX`], intensity and range to
/// `≥ 0`; a NaN or infinite number is 0. Turning the lights on for a `Gpu` emitter warns.
pub fn set_lights(p: &mut ParticleEmitterComponent, lights: ParticleLights) {
    let was = p.lights.enabled;
    p.lights = ParticleLights {
        enabled: lights.enabled,
        ratio: clamped(lights.ratio, 0.0, 1.0),
        max_lights: lights.max_lights.min(PARTICLE_LIGHTS_MAX),
        intensity: non_negative(lights.intensity),
        range: non_negative(lights.range),
    };
    if !was {
        Dishonoured::Lights.warn(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lights_op_makes_every_number_safe() {
        let mut p = ParticleEmitterComponent::default();
        let wild = ParticleLights {
            enabled: true,
            ratio: 7.0,
            max_lights: u32::MAX,
            intensity: f32::NAN,
            range: -3.0,
        };
        set_lights(&mut p, wild);
        let got = p.lights;
        assert_eq!((got.ratio, got.max_lights), (1.0, PARTICLE_LIGHTS_MAX));
        assert_eq!((got.intensity, got.range), (0.0, 0.0));
    }

    #[test]
    fn a_gpu_emitter_is_told_its_lights_do_nothing() {
        let mut p = ParticleEmitterComponent {
            simulation: rusty_components::ParticleSimulation::Gpu,
            ..Default::default()
        };
        let told = |p: &ParticleEmitterComponent| {
            let lines = crate::authoring::particles::gpu_warnings(p);
            lines.iter().any(|l| l.starts_with("particle lights"))
        };
        assert!(!told(&p));
        let on = ParticleLights {
            enabled: true,
            ..p.lights
        };
        set_lights(&mut p, on);
        assert!(told(&p));
    }
}
