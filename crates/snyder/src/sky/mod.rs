//! Where the lights of a sky stand for a place and a moment ([`Almanac`]), and what the air makes
//! of one of them ([`Air`]).
//!
//! **The compass:** +X is east, +Y is up and north is **-Z**. The engine is right-handed, so
//! that is the one north that leaves east on the right of someone facing it.

pub mod air;
pub mod astronomy;

pub use air::{Air, Dome, GroundLight, SUN_INTENSITY};
pub use astronomy::{Almanac, Moment, Moon, Place, Planets};
