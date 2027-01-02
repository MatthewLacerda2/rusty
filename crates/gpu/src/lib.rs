//! What any drawing code needs, and that knows nothing of a scene's frame: the counted GPU calls,
//! shaders, pipelines and their cache, uploaded textures, GPU timing and read-back.
//! `rusty-render` names these again as its own `gpu`, `timing` and `readback`.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "platform layer, exempt from the sim's clock ban: GPU timing is wall-clock"
)]

pub mod card;
pub mod commands;
pub mod depth;
pub mod device_errors;
pub mod device_thread;
pub mod fullscreen;
pub mod graph;
pub mod grow_buffer;
pub mod headless;
pub mod kept;
pub mod layout_entries;
pub mod motion;
pub mod ops;
pub mod pipelines;
pub mod readback;
pub mod shaders;
mod staging;
pub mod targets;
#[doc(hidden)]
pub mod test_gpu;
pub mod textures;
pub mod timing;
pub mod uniforms;

/// What the scene is drawn into, before its post effects.
pub const HDR_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

pub fn bind_entry(binding: u32, resource: wgpu::BindingResource<'_>) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry { binding, resource }
}

pub const ONLY_GROUP: u32 = 0;

/// What the renderer's device and a bake's ask for: twice wgpu's default; lavapipe reports 48.
pub const STORAGE_BUFFERS_PER_STAGE: u32 = 16;

/// The largest storage buffer `limits` allow, bound whole.
pub fn storage_buffer(limits: &wgpu::Limits) -> u64 {
    (limits.max_storage_buffer_binding_size).min(limits.max_buffer_size)
}

pub fn linear_clamp(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("Linear Clamp Sampler"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        address_mode_w: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        ..Default::default()
    })
}
