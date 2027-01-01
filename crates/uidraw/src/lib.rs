//! The in-game UI's drawing: [`UiRenderer`] turns what `rusty-ui` laid out into meshes, keeps them
//! per view ([`UiViewCache`]) and draws the canvases on the screen and in the world. It knows
//! nothing of `rusty-render`, whose frame calls it with what it reads.

#![allow(
    clippy::disallowed_types,
    reason = "platform layer: a hash map's order reaches no tick of the sim"
)]

mod blend;
mod cache;
mod clip;
mod custom;
mod draw;
mod effects;
mod geometry;
mod kept;
mod mesh;
mod pipeline;
mod renderer;
mod shape;
mod text;
mod vertex;
mod world;

#[cfg(test)]
mod fixture;

pub use cache::UiViewCache;
pub use draw::{texture_paths, UiBackdrops, UiFrame, UiGpu, UiScreen};
pub use renderer::UiRenderer;
pub use world::UiCamera;
