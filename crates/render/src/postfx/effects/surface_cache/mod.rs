//! Unity 6.7's Surface Cache Global Illumination (`docs/api/Graphics.md`).

mod lamps;
mod passes;
mod run;
mod screen;
mod targets;
mod uniform;

pub(crate) use passes::SurfaceCachePasses;
pub(crate) use targets::SurfaceCache;
pub(crate) use uniform::Eye;
#[cfg(any(test, feature = "dev"))]
pub(crate) use uniform::BOUNCES;

use super::{History, Owner, PostEffect};
use crate::postfx::params::{effect_runs, Gate, PostSource};
use rusty_components::SurfaceCache as Settings;
use rusty_core::settings::graphics_options::GraphicsOption;
use rusty_core::settings::GraphicsSettings;
use rusty_scene::view_mode::ViewMode;

pub(crate) const EFFECT: PostEffect = PostEffect {
    name: "surface_cache",
    owner: Owner::Volume,
    gate: Gate::option(GraphicsOption::SurfaceCache),
    history: History::Reads(|cx| cx.shared.surface_cache),
    module: None,
    composite: &[],
    grade: &[],
    passes: &[],
};

const VIEW_MODE: &str = "SurfaceCache";

/// Metres along a side, in the innermost ring.
const CELL: f32 = 0.5;
/// Along each axis of a ring: a power of two.
const CELLS: u32 = 64;
/// Each of cells twice as long.
const RINGS: u32 = 4;
const CAPACITY: u32 = 16_384;
/// Per patch per frame.
const RAYS: u32 = 4;
/// `rays.wgsl`'s.
const FEWER_RAYS: u32 = 2;
/// Beside them, an earlier ray traced again.
const WATCHED: u32 = 1;
/// Pixels along the tile one asks for each frame.
const TILE: u32 = 8;
/// Frames unseen: past a tile's whole turn, under `place.wgsl`'s `UNSEEN`.
const KEEP: u32 = 240;
/// A frame's share of a patch's recent light: 95% of a change in half a second.
const BLEND: f32 = 0.1;
/// Its least share of the settled light.
const SETTLED: f32 = 1.0 / 256.0;

fn draws(mode: ViewMode) -> bool {
    mode.name() == VIEW_MODE
}

const LIT_BY: [&str; 3] = ["IndirectOnly", "IndirectSource", "LightingOnly"];

/// The intensity it lights with, where it runs; a file may hold any.
pub(crate) fn wanted(post: PostSource, graphics: GraphicsSettings, mode: ViewMode) -> Option<f32> {
    let knobs = post.volume?.surface_cache;
    let shown = mode.shaded() || draws(mode) || LIT_BY.contains(&mode.name());
    if !shown || !effect_runs(graphics, EFFECT.gate, knobs.active) {
        return None;
    }
    let intensity = if knobs.intensity.is_nan() {
        Settings::default().intensity
    } else {
        knobs.intensity
    };
    Some(intensity.clamp(0.0, Settings::MAX_INTENSITY))
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod gpu;
