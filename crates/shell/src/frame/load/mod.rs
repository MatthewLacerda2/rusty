//! A `Scene.LoadAsync` in a window: the worker that prepares it while frames go on
//! (`worker`), and its GPU warm-up, a slice per frame (`warm`), before it reads ready. And the
//! sky a script fades to (`sky`).

pub mod sky;
#[cfg(test)]
mod sky_tests;
pub mod warm;
pub mod worker;

#[cfg(test)]
#[path = "warm_tests.rs"]
mod warm_tests;
