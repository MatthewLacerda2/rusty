//! What each frame and camera stage declares it touches, the order derived from that,
//! and the debug check of the writes.

#[cfg(test)]
pub(crate) mod order;
mod tags;
pub(crate) mod written;

pub(crate) use rusty_gpu::frame::graph::{Access, FrameResource};

#[cfg(test)]
mod chain_tests;
#[cfg(test)]
mod tests;
