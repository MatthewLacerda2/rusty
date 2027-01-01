//! What draws the solid path, over [`rusty_gpu`], whose modules are named again here.

pub(crate) use rusty_gpu::{
    bind_entry, commands, depth, device_errors, device_thread, fullscreen, grow_buffer, kept,
    layout_entries, linear_clamp, ops, shaders, DEPTH_FORMAT, ONLY_GROUP,
};

#[cfg(test)]
#[path = "depth_gpu_tests.rs"]
mod depth_gpu_tests;

pub(crate) mod bind_layouts;
pub(crate) mod draw_buffers;
pub(crate) mod global_group;
pub(crate) mod groups;
pub(crate) mod lightmaps;
pub(crate) mod material_cache;
pub mod memory;
pub mod mesh;
pub(crate) mod pipelines;
pub mod shader_cost;
pub(crate) mod textures;
pub(crate) mod uniforms;

#[cfg(test)]
#[path = "mesh_id_tests.rs"]
mod mesh_id_tests;

#[cfg(test)]
pub(crate) mod uniform_layout_tests;
