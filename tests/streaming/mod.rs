//! World streaming through the sim: a small city cut by `split_scene`, and a source walked
//! through it in a headless Play.

mod city;
mod demo;
mod lifecycle;
mod lua;
mod navmesh;
mod paths;
mod range;
mod world;

pub use city::{City, FAR, NEAR, STACK};
