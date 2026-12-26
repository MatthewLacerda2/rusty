//! Clustered forward (Forward+, as Unity URP) lighting: each camera bins its lights and decals
//! into [`GRID`]'s view clusters on the CPU.

mod baked;
mod bin;
mod cone;
mod footprint;
mod gpu;
mod grid;
mod lights;
mod lists;
mod unbaked;

pub(crate) use baked::BakedLamps;
#[cfg(test)]
use bin::bin;
pub(crate) use bin::shadow_requests;
pub(crate) use gpu::ClusterBuffers;
pub(crate) use grid::ClusterGrid;
pub(crate) use lights::{local_lights, LocalLight};
pub(crate) use unbaked::{drawn_mode, UnbakedNote, PREVIEWS_UNBAKED};

/// Tiles across, tiles up, depth slices: square-ish tiles on 16:9; slices exponential in
/// perspective.
pub(crate) const GRID: [u32; 3] = [16, 9, 24];

pub(crate) const CLUSTER_COUNT: usize = (GRID[0] * GRID[1] * GRID[2]) as usize;

/// Point/spot lights one camera shades; past it the least contributing drop (`lights_dropped`).
pub(crate) const MAX_VISIBLE_LIGHTS: usize = 64;

/// Lights one cluster lists: the bound on the per-pixel light loop (`cluster_lights_dropped`).
pub(crate) const MAX_CLUSTER_LIGHTS: usize = 32;

#[cfg(test)]
#[path = "bin_tests.rs"]
mod bin_tests;
#[cfg(test)]
#[path = "budget_tests.rs"]
mod budget_tests;
#[cfg(test)]
#[path = "cone_budget_tests.rs"]
mod cone_budget_tests;
#[cfg(test)]
#[path = "cone_tests.rs"]
mod cone_tests;
#[cfg(test)]
#[path = "falloff_gpu_tests.rs"]
mod falloff_gpu_tests;
#[cfg(test)]
#[path = "gpu_tests.rs"]
mod gpu_tests;
#[cfg(test)]
#[path = "lights_tests.rs"]
mod lights_tests;
#[cfg(test)]
#[path = "particle_tests.rs"]
mod particle_tests;
#[cfg(test)]
#[path = "score_tests.rs"]
mod score_tests;
#[cfg(test)]
#[path = "spheres_tests.rs"]
mod spheres_tests;
