//! Where the lights of a sky stand for a place and a moment ([`Almanac`]), what the air makes
//! of one of them ([`Air`]), what the night adds, and the panorama of it all ([`SkyBake`]).
//!
//! **The compass:** +X is east, +Y is up and north is **-Z**. The engine is right-handed, so
//! that is the one north that leaves east on the right of someone facing it.

pub mod air;
pub mod astronomy;
mod clouds;
mod night;
mod panorama;
mod time_of_day;
mod weather;

pub use air::{Air, Dome, GroundLight, SUN_INTENSITY};
pub use astronomy::{Almanac, Moment, Moon, Place, Planet, Planets};
pub use clouds::{CloudType, Mix, Name};
pub use panorama::{Body, BodyLight, MoonLight, Options, Sky, SkyBake};
pub use time_of_day::TimeOfDay;
pub use weather::Weather;
