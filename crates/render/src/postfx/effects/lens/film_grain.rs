use super::super::{Composite, EffectCx, History, Owner, Phase, PostEffect};
use crate::postfx::params::Gate;
use rusty_core::settings::graphics_options::GraphicsOption;

pub(crate) const EFFECT: PostEffect = PostEffect {
    name: "film_grain",
    owner: Owner::Volume,
    gate: Gate::option(GraphicsOption::FilmGrain),
    history: History::None("its grain is seeded by the game clock, which no redraw advances"),
    module: Some("postfx/effects/film_grain.wgsl"),
    composite: &[Composite {
        phase: Phase::Display,
        order: 20,
        function: "display",
        slots: 1,
        textures: &[],
        reads: &[],
        pack,
    }],
    grade: &[],
    passes: &[],
};

fn pack(cx: &EffectCx, slots: &mut [[f32; 4]]) {
    let Some(vc) = cx.volume() else { return };
    let grain = &vc.film_grain;
    if cx.runs(EFFECT.gate, grain.active) {
        slots[0][0] = grain.intensity.clamp(0.0, 1.0);
    }
    slots[0][1] = grain.response.clamp(0.0, 1.0);
}
