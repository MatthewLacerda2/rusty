//! Ray-traced geometry: a two-level tree walked in `rt/trace.wgsl`, or asked of the GPU
//! (`hardware`), kept over the objects its caller lists; and the lightmap bake's own, one level
//! over a `BakeScene` (`bake`). It knows nothing of `rusty-render`, whose scene fills the list.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "platform layer, exempt from the sim's clock ban: a bake and a probe time the GPU"
)]

pub mod bake;
mod bind;
pub mod build;
mod gpu;
pub mod hardware;
pub mod mesh;
pub mod packed;
pub mod probe;
pub mod shade;
pub mod top;
mod tree;
pub mod walk;

#[doc(hidden)]
pub mod fixtures;

pub use bind::layout;
pub use gpu::{LIMIT, TRI_ROOM};
pub use hardware::{Path, Support};
pub use mesh::{face, MeshTree};
pub use packed::Packed;
pub use top::{Placed, TOP_LEAF};
pub use tree::{Built, Kept, Objects, RayGpu, RayTree, Taken};

/// `rt::trace`'s bind group index.
pub const GROUP: u32 = 3;

/// The caller's number for a mesh.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MeshKey(pub u32);

#[cfg(test)]
mod grow_gpu_tests;
#[cfg(test)]
mod limit_gpu_tests;
#[cfg(test)]
mod rig;
#[cfg(test)]
mod trace_gpu_tests;
#[cfg(test)]
mod walk_tests;
