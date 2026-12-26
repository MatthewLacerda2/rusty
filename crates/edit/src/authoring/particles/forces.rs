use glam::Vec3;

use rusty_components::particle::{
    AttractForce, LifetimeForce, NoiseForce, ParticleForces, VortexForce, NOISE_MAX_OCTAVES,
};
use rusty_components::ParticleEmitterComponent;
use rusty_scene::rules::sanitize::{finite, finite3, finite3_or, finite_curve, non_negative};

/// Frequency and radius are clamped to `≥ 0` and the octaves to 1..3; a NaN or infinite number
/// is 0, and a NaN or infinite vortex axis keeps the one held.
// lint: allow(sanitize) each force's floats go through its own setter
pub fn set_forces(p: &mut ParticleEmitterComponent, forces: ParticleForces) {
    let ParticleForces {
        noise,
        force,
        vortex,
        attract,
    } = forces;
    set_noise(p, noise);
    set_force(p, force);
    set_vortex(p, vortex);
    set_attract(p, attract);
}

// lint: allow(sanitize) field by field below
pub fn set_noise(p: &mut ParticleEmitterComponent, noise: NoiseForce) {
    p.forces.noise = NoiseForce {
        strength: finite(noise.strength),
        frequency: non_negative(noise.frequency),
        scroll_speed: finite(noise.scroll_speed),
        octaves: noise.octaves.clamp(1, NOISE_MAX_OCTAVES),
    };
}

// lint: allow(sanitize) field by field below
pub fn set_force(p: &mut ParticleEmitterComponent, force: LifetimeForce) {
    p.forces.force = LifetimeForce {
        acceleration: finite3(force.acceleration),
        over_life: finite_curve(force.over_life),
    };
}

// lint: allow(sanitize) field by field below
pub fn set_vortex(p: &mut ParticleEmitterComponent, vortex: VortexForce) {
    p.forces.vortex = VortexForce {
        strength: finite(vortex.strength),
        pull: finite(vortex.pull),
        axis: finite3_or(vortex.axis, p.forces.vortex.axis),
    };
}

// lint: allow(sanitize) field by field below
pub fn set_attract(p: &mut ParticleEmitterComponent, attract: AttractForce) {
    let point: Vec3 = finite3(attract.point);
    p.forces.attract = AttractForce {
        strength: finite(attract.strength),
        point,
        radius: non_negative(attract.radius),
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn force_ops_make_every_number_safe() {
        let mut p = ParticleEmitterComponent::default();
        let mut f = ParticleForces {
            noise: NoiseForce {
                strength: f32::NAN,
                frequency: -1.0,
                scroll_speed: f32::INFINITY,
                octaves: 9,
            },
            ..Default::default()
        };
        f.force.acceleration = Vec3::new(f32::NAN, 1.0, 0.0);
        f.vortex.axis = Vec3::NAN;
        f.vortex.pull = f32::NEG_INFINITY;
        f.attract.radius = -2.0;
        f.attract.point = Vec3::INFINITY;
        set_forces(&mut p, f);
        let got = &p.forces;
        assert_eq!(got.noise.strength, 0.0);
        assert_eq!((got.noise.frequency, got.noise.scroll_speed), (0.0, 0.0));
        assert_eq!(got.noise.octaves, 3);
        assert!(got.force.acceleration.is_finite());
        assert_eq!((got.vortex.axis, got.vortex.pull), (Vec3::Y, 0.0));
        assert_eq!((got.attract.radius, got.attract.point), (0.0, Vec3::ZERO));
    }
}
