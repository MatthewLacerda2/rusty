#![deny(clippy::unwrap_used)]
//! A level's open air as sound travels it: zones, the openings that join them, and in each zone
//! points and which of them see each other. `Audio.BakePaths()` makes it.

mod compare;
mod file;
pub mod net;
mod paths;
mod rooms;
mod walls;

pub use compare::{compare, Difference, Input};
pub use file::{decode, encode};
pub use paths::{BakedFrom, Echo, Face, Gate, Link, Opening, Point, Settings, SoundPaths, Zone};
pub use rooms::Place;
pub use walls::{gain, loss, Solid, LOSS_PER_METRE, OCCLUDED_GAIN, WALL_LOSS};

/// The layers that muffle a sound, and so close a route, unless a game says otherwise.
pub const OCCLUDER_LAYERS: u32 = u32::MAX;

/// Decibels a full turn back takes: 6 at a right angle, what a wall's edge leaves of a sound at
/// the brink of its shadow.
pub const BEND_LOSS: f32 = 12.0;

/// Metres rays to a sound stop short: an impact lies on the face it struck.
pub const SURFACE_CLEARANCE: f32 = 0.03;
