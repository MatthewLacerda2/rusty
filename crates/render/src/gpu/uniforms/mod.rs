//! The solid path's records, mirrors of `engine/shaders/forward/bindings.wgsl`'s. What every pass
//! shares (`common.wgsl`'s) is [`rusty_gpu::uniforms`].

mod instance;
mod material;
mod records;

#[cfg(test)]
mod ambient_gpu_tests;
#[cfg(test)]
mod ambient_skybox_gpu_tests;

pub(crate) use instance::{pack_detail_shift, pack_in_bake, InstanceData, ObjectData, DETAIL_MASK};
pub(crate) use material::{
    DetailUniform, DrawUniform, LevelMapsUniform, MappingUniform, MaterialData, SurfaceUniform,
    MATERIAL_DATA_WORDS,
};
pub(crate) use records::{RecordTable, RecordWords};
pub(crate) use rusty_gpu::uniforms::*;
