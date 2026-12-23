//! stored-format: a world manifest (`*.world.json`), the pieces a large world is cut into
//! and where each lies, beside the piece scenes it names
//!
//! World streaming: a world cut into scene pieces, loaded as a source nears them.

pub mod manifest;
pub mod stand_in;

mod check;
mod shown;
mod streamer;
mod tick;

pub use manifest::{Piece, WorldManifest};
pub use shown::StandInFile;
pub use stand_in::{Atlas, StandIn};
pub use streamer::Streaming;

#[cfg(test)]
mod tests;
