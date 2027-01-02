//! The post chain: the frame's colour through every post effect, in one list that a crate above
//! adds its own to (`effects::Effects::with`). It knows nothing of `rusty-render`, which fills what
//! an effect reads (`effects::PassCx`).

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "platform layer, exempt from the sim's clock ban: a pass is timed on the GPU"
)]

pub mod effects;
#[cfg(test)]
mod fixture;
pub mod grade;
mod inputs;
pub mod params;
pub mod reads;
mod run;
mod setup;

pub use inputs::PostFxContext;

use glam::Mat4;

/// Mirrors `PostParams` in `postfx/params.wgsl`.
#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct PostParams {
    pub inv_view_proj: [f32; 16],
    pub view_proj: [f32; 16],
    /// w: the game time, which authored effects read as `game_time()`.
    pub camera_pos: [f32; 4],
}

impl Default for PostParams {
    fn default() -> Self {
        let id = Mat4::IDENTITY.to_cols_array();
        Self {
            inv_view_proj: id,
            view_proj: id,
            camera_pos: [0.0; 4],
        }
    }
}

pub struct PfxTarget {
    pub texture: rusty_gpu::targets::TargetTexture,
    pub view: wgpu::TextureView,
}

impl PfxTarget {
    /// One the `surface_cache` row of the memory table counts, so `targets` does not.
    pub fn uncounted(self) -> Self {
        Self {
            texture: self.texture.uncounted(),
            view: self.view,
        }
    }
}

pub struct PostFx {
    pub effects: &'static effects::Effects,
    pub(crate) composite_pipeline: wgpu::RenderPipeline,
    pub(crate) fxaa_pipeline: wgpu::RenderPipeline,
    pub copy_pipeline: wgpu::RenderPipeline,
    pub grade: grade::GradeLut,
    pub exposure: effects::exposure::ExposureMeter,
    pub custom: effects::custom_effects::CustomChain,
    pub(crate) io_layout: wgpu::BindGroupLayout,
    pub(crate) effect_textures: effects::textures::CompositeTextures,

    pub params_buffer: wgpu::Buffer,
    pub(crate) fx_buffer: wgpu::Buffer,
    pub sampler: wgpu::Sampler,

    pub scene_hdr: PfxTarget,
    pub bloom_dirt: Option<std::rc::Rc<rusty_gpu::textures::GpuTexture>>,
    pub ldr: PfxTarget,
    pub full_size: (u32, u32),
    pub chain_size: (u32, u32),
    output_format: wgpu::TextureFormat,

    pub targets: effects::Slots,
}

/// Float, so bright pixels survive for bloom and the tonemap.
pub use rusty_gpu::HDR_FORMAT;
