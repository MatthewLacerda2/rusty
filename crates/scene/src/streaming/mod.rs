//! stored-format: a world manifest (`*.world.json`), the pieces a large world is cut into
//! and where each lies, beside the piece scenes it names
//!
//! World streaming: a world cut into scene pieces, loaded as a source nears them.

pub mod manifest;

mod check;

pub use manifest::{Piece, WorldManifest};

#[cfg(test)]
mod tests;
