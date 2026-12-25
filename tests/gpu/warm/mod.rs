//! A load's GPU warm-up (`render::warm`) over the load path itself: a scene
//! saved, prepared off the frame as the background load prepares it, warmed, and
//! swapped in. What the plan lists is `render`'s own test (`warm::plan_tests`).

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "the warm-up's hang guard times the wait with the wall clock; the sim under test never reads it"
)]

mod first_frame;
mod ops;
mod prefab;
mod shader_first;
