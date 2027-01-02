//! What a ray's hit reads to be shaded (`rt/shade.wgsl`, group [`SHADE`]): the group's layout
//! and the maps' array.

mod array;
mod maps;
mod pass;

pub use maps::{HitMaps, Layers, NONE};
pub use pass::ShadePasses;

/// `rt::shade`'s bind group index.
pub const SHADE: u32 = 2;
