#![deny(clippy::unwrap_used)]
//! A level's open air as sound travels it: zones, the openings that join them, and in each zone
//! points and which of them see each other. `Audio.BakePaths()` makes it.

mod compare;
mod file;
mod paths;
mod rooms;

pub use compare::{compare, Difference, Input};
pub use file::{decode, encode};
pub use paths::{BakedFrom, Echo, Face, Gate, Link, Opening, Point, Settings, SoundPaths, Zone};
pub use rooms::Place;

/// The layers that muffle a sound, and so close a route, unless a game says otherwise.
pub const OCCLUDER_LAYERS: u32 = u32::MAX;
