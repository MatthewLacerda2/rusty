use glam::{Quat, Vec3};

use super::simulation::GpuSim;
use super::space::EmitterFrame;
use super::surface::AreaTable;
use super::trails::{TrailRef, TrailStore};
use rusty_core::random::Random;

/// One live particle: runtime state, never serialized.
#[derive(Clone, Copy, Debug)]
pub struct Particle {
    pub position: Vec3,
    /// World-space velocity (units/second).
    pub velocity: Vec3,
    pub age: f32,
    /// Total lifetime in seconds; despawns when `age >= lifetime`.
    pub lifetime: f32,
    pub size: f32,
    /// Radians, about the view axis.
    pub rotation: f32,
    pub color: [f32; 4],
    pub start_frame: u32,
    pub axis: Vec3,
    pub turn: Quat,
    /// Four numbers a script keeps per particle (Unity's *Custom Data*): zero at
    /// birth, never read by the engine, written by `Particles.SetParticles`.
    pub custom: [f32; 4],
    pub trail: TrailRef,
    pub light: bool,
}

impl Particle {
    pub fn at(position: Vec3, size: f32, color: [f32; 4], lifetime: f32) -> Self {
        Self {
            position,
            velocity: Vec3::ZERO,
            age: 0.0,
            lifetime,
            size,
            rotation: 0.0,
            color,
            start_frame: 0,
            axis: Vec3::Y,
            turn: Quat::IDENTITY,
            custom: [0.0; 4],
            trail: TrailRef::Undecided,
            light: false,
        }
    }

    pub fn orientation(&self) -> Quat {
        let axis = self.axis.try_normalize().unwrap_or(Vec3::Y);
        let tumble = Quat::from_axis_angle(axis, self.rotation);
        if self.turn == Quat::IDENTITY {
            tumble
        } else {
            self.turn * tumble
        }
    }

    /// Normalised life in `[0, 1]` (0 at birth, 1 at death).
    pub fn life_t(&self) -> f32 {
        if self.lifetime <= 0.0 {
            1.0
        } else {
            (self.age / self.lifetime).clamp(0.0, 1.0)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SubEmitEvent {
    pub target: u32,
    pub position: Vec3,
    pub velocity: Vec3,
}

/// Reset on entering Play.
#[derive(Clone, Debug)]
pub struct EmitterRuntime {
    pub particles: Vec<Particle>,
    pub gpu: GpuSim,
    pub trails: TrailStore,
    pub spawn_accum: f32,
    pub rng: Random,
    pub burst_fired: bool,
    pub initialized: bool,
    /// Firings not yet dispatched.
    pub pending: Vec<SubEmitEvent>,
    pub anchor: Option<EmitterFrame>,
    pub base: Option<EmitterFrame>,
    pub frame: Option<EmitterFrame>,
    /// Origin shifts, metres.
    pub shifted: Vec3,
    pub time: f64,
    /// Bumped by a tick, emit, clear or scripted write; a script's write checks the one its read
    /// recorded. The sim never reads it.
    pub revision: u64,
    /// Held once a mesh was sampled: losing it then stops births.
    pub surface: Option<std::sync::Arc<AreaTable>>,
    pub surface_warned: bool,
}

impl Default for EmitterRuntime {
    fn default() -> Self {
        Self {
            particles: Vec::new(),
            gpu: GpuSim::default(),
            trails: TrailStore::default(),
            spawn_accum: 0.0,
            rng: Random::new(0),
            burst_fired: false,
            initialized: false,
            pending: Vec::new(),
            anchor: None,
            base: None,
            frame: None,
            shifted: Vec3::ZERO,
            time: 0.0,
            revision: 0,
            surface: None,
            surface_warned: false,
        }
    }
}

impl super::ParticleEmitterComponent {
    pub fn config(&self) -> Self {
        macro_rules! copy {
            ($($field:ident),* $(,)?) => {{
                let Self { runtime: _, $($field),* } = self;
                Self { runtime: EmitterRuntime::default(), $($field: Clone::clone($field)),* }
            }};
        }
        copy!(
            active,
            emit_mode,
            blend,
            collision,
            texture,
            rate,
            burst_count,
            max_particles,
            looping,
            simulation_space,
            simulation,
            shape,
            emit_from,
            lifetime,
            speed,
            direction,
            spread,
            gravity,
            size,
            rotation,
            color,
            size_over_life,
            color_over_life,
            drag,
            rotation_speed,
            bounciness,
            sub_emitters,
            seed,
            render,
            forces,
            trails,
            lights,
            depth_collision,
            collision_source,
        )
    }
}
