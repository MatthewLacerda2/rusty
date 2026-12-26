//! Editor↔Lua-API convergence over the shared `edit::authoring` ops.
//!
//! Each first-class component whose card was routed through a shared op has its Lua
//! `*.Set*` bindings AND the shared op driven against two sibling entities; the
//! resulting component state must be byte-identical. That pins single-sourcing: the
//! editor card calls the same op the binding does, so the egui panel and the Lua
//! surface can never drift (mirrors
//! `material_library::api_parity::lua_material_api_and_shared_op_converge`).

mod animator;
mod depth_of_field;
mod graphics;
mod lens;
mod lens_flare;
mod light;
mod nav_agent;
mod particles;
mod physics;
mod ribbons;
mod scene_settings;
mod sky;
mod ssil;
mod ssr;
mod surface_cache;
