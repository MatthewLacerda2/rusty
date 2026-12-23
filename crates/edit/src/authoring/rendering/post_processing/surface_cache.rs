use super::Effect;
use crate::authoring::fields::table::effect;
use rusty_components::{PostProcessingComponent, SurfaceCache};

pub fn set_active(vc: &mut PostProcessingComponent, active: bool) {
    vc.surface_cache.active = active;
}

pub const EFFECT: Effect = Effect {
    name: "surface_cache",
    field: effect!(surface_cache, |c, v: SurfaceCache| {
        set_active(c, v.active);
    }),
    knobs: &[],
};
