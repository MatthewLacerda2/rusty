//! Each `#[repr(C)]` struct here mirrors one in `engine/shaders/`, in `common.wgsl` or `lighting/`,
//! named apart (`CameraUniform` is `CameraUniforms`, `ClusterUniform` is `Clusters`): change both.

mod probe;
mod sky;

#[cfg(test)]
mod procedural_sky_gpu_tests;

pub use probe::{luminance_sh, ReflectionProbeUniform, MAX_REFLECTION_PROBES};
pub use sky::{panorama, ProceduralSkyUniform};

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct CameraUniform {
    pub view_proj: [f32; 16],
    pub camera_pos: [f32; 3],
    pub time: f32,
    pub fog: FogUniform,
    pub clusters: ClusterUniform,
    pub prev_view_proj: [f32; 16],
    pub stack: [f32; 4],
    pub inv_view_proj: [f32; 16],
    pub ssr: [f32; 4],
    pub ssil: [f32; 4],
    pub lod: [f32; 4],
    pub volumetric: [f32; 4],
    /// x: `rusty_scene::view_mode::ViewMode::id`.
    pub view: [u32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ClusterUniform {
    pub view_z: [f32; 4],
    pub slices: [f32; 4],
    pub dims: [u32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct FogUniform {
    pub color: [f32; 3],
    pub mode: u32,
    pub start: f32,
    pub end: f32,
    pub density: f32,
    pub height_falloff: f32,
    pub base_height: f32,
    pub _pad: [f32; 3],
}

impl FogUniform {
    pub fn from_settings(fog: &rusty_scene::FogSettings) -> Self {
        Self {
            color: fog.color.to_array(),
            mode: fog.mode.to_index(),
            start: fog.start,
            end: fog.end,
            density: fog.density,
            height_falloff: fog.height_falloff,
            base_height: fog.base_height,
            _pad: [0.0; 3],
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct AmbientLightUniform {
    pub color: [f32; 3],
    pub intensity: f32,
    pub gradient_sky: [f32; 3],
    pub mode: f32,
    pub gradient_equator: [f32; 3],
    pub _pad_equator: f32,
    pub gradient_ground: [f32; 3],
    pub _pad_ground: f32,
    pub sky_sh: [[f32; 4]; 9],
}

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct DirectionalLightUniform {
    pub direction: [f32; 3],
    pub _pad1: f32,
    pub color: [f32; 3],
    pub intensity: f32,
    pub baked: f32,
    pub bounce_baked: f32,
    pub mask_channel: f32,
    pub _pad2: f32,
}

/// Slot 0 is the sun, the cascaded-shadow caster; more are dropped. `common.wgsl`'s
/// `array<DirectionalLight, 4>` must match.
pub const MAX_DIRECTIONAL_LIGHTS: usize = 4;

#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
pub struct LightingUniform {
    // `ambient` then `sky` lead the struct: the sky passes bind that prefix, `skybox.wgsl` with
    // `panorama` after them.
    pub ambient: AmbientLightUniform,
    pub sky: ProceduralSkyUniform,
    pub panorama: [f32; 4],
    pub dir_lights: [DirectionalLightUniform; MAX_DIRECTIONAL_LIGHTS],
    pub num_dir_lights: u32,
    pub sky_textured: f32,
    pub diffuse_wrap: f32,
    pub baked_specular: f32,
    pub shadowmask: f32,
    pub masks_bound: f32,
    /// Suns a bake holds, in the slots after the live ones. Only what has no lightmap of its own
    /// to show them (`stand_in.wgsl`) reads them.
    pub num_baked_dir_lights: u32,
    pub _pad_baked_dir_lights: f32,
    pub refl_probes: [ReflectionProbeUniform; MAX_REFLECTION_PROBES],
}

const _: () = assert!(
    std::mem::size_of::<LightingUniform>() <= 64 << 10,
    "past the 64 KiB a uniform binding holds: move `refl_probes` to a storage buffer"
);
