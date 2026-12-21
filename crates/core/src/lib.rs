// Bare `.unwrap()` is denied in every sim module: use `?` or a documented `.expect(...)`.
#![deny(clippy::unwrap_used)]

pub mod application;
pub mod clipboard;
pub mod collections;
pub mod color;
pub mod curve;
pub mod frame_stats;
pub mod fs;
pub mod hash;
pub mod hulls;
pub mod input;
pub mod naming;
pub mod paths;
pub mod project;
pub mod quiet;
pub mod random;
pub mod settings;
pub mod storage;
pub mod view_mode;
pub mod wake;

/// For `named_enum!`'s expansion: a crate calling the macro needs no serde dependency.
#[doc(hidden)]
pub use serde as __serde;
