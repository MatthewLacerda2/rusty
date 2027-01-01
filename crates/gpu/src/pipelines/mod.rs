//! Pipelines built on first use and kept from one launch to the next.

pub mod cache;
mod lazy;
pub mod winding;

pub use lazy::{lazy_compute, LazyCompute, LazyPipeline};
pub use winding::{FacedPipeline, Facing};
