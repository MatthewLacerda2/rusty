//! Unity 6.7's Surface Cache Global Illumination, its first stage: nothing is lit by it yet
//! (`docs/api/Graphics.md`).

mod passes;
mod run;
mod targets;
mod uniform;

pub(crate) use passes::SurfaceCachePasses;
pub(crate) use targets::SurfaceCache;

use super::{History, Owner, PostEffect};
use crate::postfx::params::{effect_runs, Gate, PostSource};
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

/// Metres along a side.
const CELL: f32 = 0.5;
/// Along each axis of the region, a power of two.
const CELLS: u32 = 64;
/// Four times the region's floor.
const CAPACITY: u32 = 16_384;
/// Per patch per frame.
const RAYS: u32 = 4;
/// Pixels along the tile one asks for each frame.
const TILE: u32 = 8;
/// Frames unseen: past a tile's whole turn, under `place.wgsl`'s `FREE`.
const KEEP: u32 = 240;
/// A frame's share of a settled patch: 95% of a change in half a second.
const BLEND: f32 = 0.1;

fn draws(mode: ViewMode) -> bool {
    mode.name() == VIEW_MODE
}

pub(crate) fn wanted(post: PostSource, graphics: GraphicsSettings, mode: ViewMode) -> bool {
    let on = post.volume.is_some_and(|vc| vc.surface_cache.active);
    (mode.shaded() || draws(mode)) && effect_runs(graphics, EFFECT.gate, on)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod gpu;
