//! The renderer's frame, timed by [`rusty_gpu::timing`].

mod clock;
mod frame;

pub use clock::ClockProbe;
pub use rusty_gpu::timing::*;

#[cfg(test)]
mod budget_gpu_tests;
#[cfg(test)]
mod level_change_gpu_tests;
#[cfg(test)]
mod tests;
