//! World streaming through the sim: a small city cut by `split_scene`, and a source walked
//! through it in a headless Play.

mod bake_verb;
mod baked;
mod city;
mod demo;
mod lifecycle;
mod lua;
mod navmesh;
mod paths;
mod range;
mod stand_ins;
mod world;

pub use baked::bake;
pub use city::{cut, City, BOXES, FAR, NEAR, STACK};
