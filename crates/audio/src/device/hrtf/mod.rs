//! `headphones_3d`: a filter for each ear in place of the pan, from a measured dummy head
//! (`kemar/README.md`, packed by `pack.py`).

mod filter;
mod rank;
mod resample;
mod set;

pub use filter::{Head, VOICES};
pub(super) use rank::rank;
pub use set::HeadSet;

#[cfg(test)]
mod bass_tests;
#[cfg(test)]
mod crossover_tests;
#[cfg(test)]
mod filter_tests;
#[cfg(test)]
mod head_tests;
#[cfg(test)]
mod set_tests;
