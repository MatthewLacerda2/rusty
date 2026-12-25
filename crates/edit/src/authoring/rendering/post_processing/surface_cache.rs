use super::{Effect, Knob};
use crate::authoring::fields::table::effect;
use rusty_components::{PostProcessingComponent, SurfaceCache};
use rusty_scene::rules::sanitize::clamped;

pub fn set_active(vc: &mut PostProcessingComponent, active: bool) {
    vc.surface_cache.active = active;
}

pub fn set_intensity(vc: &mut PostProcessingComponent, intensity: f32) {
    vc.surface_cache.intensity = clamped(intensity, 0.0, SurfaceCache::MAX_INTENSITY);
}

pub const EFFECT: Effect = Effect {
    name: "surface_cache",
    field: effect!(surface_cache, |c, v: SurfaceCache| {
        set_active(c, v.active);
        set_intensity(c, v.intensity);
    }),
    knobs: &[Knob {
        field: "intensity",
        api: Some("SurfaceCacheIntensity"),
        get: |vc| vc.surface_cache.intensity,
        set: set_intensity,
    }],
};
