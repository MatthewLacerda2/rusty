//! `ParticleForces` placed in the space a particle is stored in.

use glam::{Mat4, Vec3};

use super::noise::curl;
use super::ParticleForces;
use crate::particle::{EmitterFrame, SimulationSpace};

pub const NOISE_MAX_OCTAVES: u32 = 3;
/// Past this, lattice neighbours are no longer told apart: no noise.
pub const NOISE_MAX_COORD: f32 = 1e9;
/// Nearer than this, a direction is undefined.
pub const ON_AXIS: f32 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ForceField {
    /// Stored → simulation space.
    pub to_sim: Mat4,
    pub from_sim: Mat4,
    pub noise_strength: f32,
    pub noise_frequency: f32,
    pub noise_scroll: f32,
    pub noise_octaves: u32,
    pub force: Vec3,
    pub vortex_center: Vec3,
    /// Unit, or zero when off.
    pub vortex_axis: Vec3,
    pub vortex_strength: f32,
    pub vortex_pull: f32,
    pub attract_point: Vec3,
    pub attract_strength: f32,
    pub attract_radius: f32,
}

fn finite(v: f32) -> f32 {
    if v.is_finite() {
        v
    } else {
        0.0
    }
}

fn finite3(v: Vec3) -> Vec3 {
    if v.is_finite() {
        v
    } else {
        Vec3::ZERO
    }
}

impl ForceField {
    /// `home` is the emitter's frame in the stored space, `shifted` what origin shifts added to
    /// it (a `World` emitter's noise takes it back out). `None` when all are off, so such an
    /// emitter steps bit for bit as before. Scene files are unchecked: made safe here too.
    pub fn new(
        forces: &ParticleForces,
        space: SimulationSpace,
        home: EmitterFrame,
        shifted: Vec3,
    ) -> Option<Self> {
        let ParticleForces {
            noise,
            force,
            vortex,
            attract,
        } = forces;
        let noise_strength = finite(noise.strength);
        let acceleration = finite3(force.acceleration);
        let (mut vortex_strength, mut vortex_pull) = (finite(vortex.strength), finite(vortex.pull));
        let attract_strength = finite(attract.strength);
        let attract_radius = finite(attract.radius).max(0.0);
        let octaves = if noise_strength == 0.0 {
            0
        } else {
            noise.octaves.clamp(1, NOISE_MAX_OCTAVES)
        };
        let axis = (home.rotation * finite3(vortex.axis)).normalize_or_zero();
        if axis == Vec3::ZERO {
            (vortex_strength, vortex_pull) = (0.0, 0.0);
        }
        let attracting = attract_strength != 0.0 && attract_radius > 0.0;
        let vortexing = vortex_strength != 0.0 || vortex_pull != 0.0;
        if octaves == 0 && acceleration == Vec3::ZERO && !vortexing && !attracting {
            return None;
        }
        let local = space == SimulationSpace::Local;
        let inverse = home.matrix.inverse();
        let (to_sim, from_sim) = if local && inverse.is_finite() {
            (inverse, home.matrix)
        } else {
            (Mat4::from_translation(-shifted), Mat4::IDENTITY)
        };
        Some(Self {
            to_sim,
            from_sim,
            noise_strength,
            noise_frequency: finite(noise.frequency),
            noise_scroll: finite(noise.scroll_speed),
            noise_octaves: octaves,
            force: finite3(home.matrix.transform_vector3(acceleration)),
            vortex_center: finite3(home.origin()),
            vortex_axis: if vortexing { axis } else { Vec3::ZERO },
            vortex_strength,
            vortex_pull,
            attract_point: finite3(home.matrix.transform_point3(finite3(attract.point))),
            attract_strength: if attracting { attract_strength } else { 0.0 },
            attract_radius,
        })
    }

    /// `scale`: the force curve at its age; `time`: seconds run when the step starts.
    pub fn acceleration(&self, position: Vec3, scale: f32, time: f32) -> Vec3 {
        let mut a = self.force * scale;
        a += self.noise(position, time);
        a += self.vortex(position);
        a + self.attract(position)
    }

    fn noise(&self, position: Vec3, time: f32) -> Vec3 {
        if self.noise_octaves == 0 {
            return Vec3::ZERO;
        }
        let at = self.to_sim.transform_point3(position);
        let q = at * self.noise_frequency + Vec3::splat(time * self.noise_scroll);
        let swirl = curl(q, self.noise_octaves);
        self.from_sim.transform_vector3(swirl * self.noise_strength)
    }

    fn vortex(&self, position: Vec3) -> Vec3 {
        let from = position - self.vortex_center;
        let radial = from - self.vortex_axis * from.dot(self.vortex_axis);
        let distance = radial.length();
        if self.vortex_axis == Vec3::ZERO || distance <= ON_AXIS {
            return Vec3::ZERO;
        }
        let out = radial / distance;
        self.vortex_axis.cross(out) * self.vortex_strength - out * self.vortex_pull
    }

    fn attract(&self, position: Vec3) -> Vec3 {
        let to = self.attract_point - position;
        let distance = to.length();
        if self.attract_strength == 0.0 || distance <= ON_AXIS || distance >= self.attract_radius {
            return Vec3::ZERO;
        }
        to / distance * (self.attract_strength * (1.0 - distance / self.attract_radius))
    }
}
