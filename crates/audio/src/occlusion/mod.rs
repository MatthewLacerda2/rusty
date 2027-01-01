mod maestro;
pub mod routes;

use std::collections::BTreeMap;

use glam::Vec3;

use super::backend::VoiceId;
use super::mixer::settings::LOW_PASS_OFF;
use routes::{Around, Muffled};
pub use rusty_acoustics::SURFACE_CLEARANCE;
use rusty_components::AudioSourceComponent;

/// Metres to what first blocks `from → to`, past entity `ignore`, its ancestors and
/// layers outside `mask`.
pub type Occluder = Box<dyn Fn(Vec3, Vec3, Option<u32>, u32) -> Option<f32>>;

/// Gain at full occlusion.
pub const OCCLUDED_GAIN: f32 = 0.35;
/// Low-pass Hz at full occlusion.
pub const OCCLUDED_CUTOFF: f32 = 800.0;
/// Unscaled seconds for `0 ↔ 1`.
pub const FADE_SECONDS: f32 = 0.25;
/// Metres to each side ray's target.
pub const SOURCE_SPREAD: f32 = 0.5;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OcclusionSettings {
    pub strength: f32,
    pub layer_mask: u32,
    pub voices_per_tick: u32,
}

impl Default for OcclusionSettings {
    fn default() -> Self {
        Self {
            strength: 1.0,
            layer_mask: rusty_acoustics::OCCLUDER_LAYERS,
            voices_per_tick: 16,
        }
    }
}

pub fn effect(occlusion: f32) -> (f32, f32) {
    let o = occlusion.clamp(0.0, 1.0);
    if o <= 0.0 {
        return (1.0, LOW_PASS_OFF);
    }
    let gain = 1.0 - o * (1.0 - OCCLUDED_GAIN);
    (
        gain,
        LOW_PASS_OFF * (OCCLUDED_CUTOFF / LOW_PASS_OFF).powf(o),
    )
}

/// Middle and sides, level (none dips into the floor). A side stops short of what is
/// beside the source, and is never wider than the source is far.
pub fn ray_targets(
    listener: Vec3,
    source: Vec3,
    hit: impl Fn(Vec3, Vec3) -> Option<f32>,
) -> [Vec3; 3] {
    let to_source = source - listener;
    let distance = to_source.length();
    let middle = if distance > SURFACE_CLEARANCE {
        source - to_source * (SURFACE_CLEARANCE / distance)
    } else {
        listener
    };
    let right = to_source.cross(Vec3::Y).try_normalize().unwrap_or(Vec3::X);
    let spread = SOURCE_SPREAD.min(distance);
    let side = |dir: Vec3| {
        let reach = match hit(middle, middle + dir * spread) {
            Some(wall) => (wall - SURFACE_CLEARANCE).max(0.0),
            None => spread,
        };
        middle + dir * reach
    };
    [middle, side(-right), side(right)]
}

/// The blocked share of [`ray_targets`].
pub fn cast(listener: Vec3, source: Vec3, hit: impl Fn(Vec3, Vec3) -> Option<f32>) -> f32 {
    let targets = ray_targets(listener, source, &hit);
    let blocked = targets.iter().filter(|&&t| hit(listener, t).is_some());
    blocked.count() as f32 / targets.len() as f32
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VoiceOcclusion {
    pub target: f32,
    pub value: f32,
}

impl VoiceOcclusion {
    pub fn at(value: f32) -> Self {
        Self {
            target: value,
            value,
        }
    }

    pub fn step(&mut self, dt: f32) {
        let reach = dt.max(0.0) / FADE_SECONDS;
        let delta = (self.target - self.value).clamp(-reach, reach);
        self.value += delta;
    }
}

#[derive(Default)]
pub struct Occlusion {
    pub(super) settings: OcclusionSettings,
    pub(super) occluder: Option<Occluder>,
    pub(super) listener: Vec3,
    pub(super) voices: BTreeMap<VoiceId, VoiceOcclusion>,
    pub(super) cursor: Option<VoiceId>,
    pub(super) routes: routes::Routes,
    pub(crate) modes: crate::propagation::Modes,
}

impl Occlusion {
    pub fn factor(&self, id: VoiceId) -> f32 {
        self.voices.get(&id).map_or(0.0, |v| v.value)
    }

    pub fn applied(&self, id: VoiceId) -> f32 {
        self.factor(id) * self.settings.strength
    }

    /// What a voice is heard by beside its wall; `None` with no wall or no route.
    pub(super) fn around(
        &self,
        id: VoiceId,
        source: &AudioSourceComponent,
        at: Vec3,
        listener: Vec3,
    ) -> Option<Around> {
        let route = self.routes.route(id)?;
        let voice = Muffled {
            at,
            entity: None,
            source,
            through: 0.0,
            occlusion: self.applied(id),
        };
        self.routes.around_of(route, listener, &voice)
    }
}

#[cfg(test)]
#[path = "occlusion_tests.rs"]
mod occlusion_tests;

#[cfg(test)]
#[path = "rays_tests.rs"]
mod rays_tests;
