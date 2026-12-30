//! Pins each Rust uniform mirror to its WGSL struct, every member offset and the size, as
//! naga composes it.

use std::mem::{offset_of, size_of};

use super::uniforms::{AmbientLightUniform, CameraUniform, LightingUniform};
use crate::clusters::LocalLight;
use crate::decals::GpuDecal;
use crate::ibl::reflection_probes::ReflectionProbeUniform;
use crate::passes::shadows::atlas::ShadowTile;
use rusty_shadergen::compose;

mod draw;
mod postfx;

const PROBE: &str = "#import postfx::params::PostParams\n\
#import common::{CameraUniforms, Decal, LightingUniforms, LocalLight, ShadowTile}\n\
@group(0) @binding(0) var<uniform> camera: CameraUniforms;\n\
@group(0) @binding(1) var<uniform> lighting: LightingUniforms;\n\
@group(0) @binding(7) var<storage, read> lights: array<LocalLight>;\n\
@group(0) @binding(8) var<storage, read> tiles: array<ShadowTile>;\n\
@group(0) @binding(10) var<storage, read> decals: array<Decal>;\n\
@group(1) @binding(0) var<uniform> post: PostParams;\n\
@fragment fn fs_main() -> @location(0) vec4<f32> {\n\
    return vec4<f32>(camera.time + lighting.sky_textured + lights[0].range + tiles[0].params.x\n\
        + decals[0].fade.x + post.camera_pos.x);\n\
}\n";

fn wgsl_struct(name: &str) -> (Vec<(String, usize)>, usize) {
    wgsl_struct_in(PROBE, name)
}

pub(crate) fn wgsl_struct_in(probe: &str, name: &str) -> (Vec<(String, usize)>, usize) {
    let mut composer = compose::composer_with_common(rusty_shadergen::engine_shader_dir()).unwrap();
    let module = compose::compose(&mut composer, probe, "probe.wgsl").unwrap();
    let found = module
        .types
        .iter()
        .find_map(|(_, ty)| match &ty.inner {
            wgpu::naga::TypeInner::Struct { members, span }
                if ty.name.as_deref().is_some_and(|n| n.contains(name)) =>
            {
                let members = members
                    .iter()
                    .map(|m| (m.name.clone().unwrap_or_default(), m.offset as usize))
                    .collect();
                Some((members, *span as usize))
            }
            _ => None,
        })
        .unwrap_or_else(|| panic!("{name} in the composed module"));
    found
}

fn assert_layout(name: &str, pairs: &[(&str, usize)], size: usize) {
    assert_members(wgsl_struct(name), name, pairs, size);
}

pub(crate) fn assert_members(
    (members, span): (Vec<(String, usize)>, usize),
    name: &str,
    pairs: &[(&str, usize)],
    size: usize,
) {
    for (member, rust) in pairs {
        let wgsl = members
            .iter()
            .find(|(m, _)| m == member)
            .unwrap_or_else(|| panic!("WGSL member `{name}.{member}` missing"))
            .1;
        assert_eq!(wgsl, *rust, "{name}.{member}");
    }
    assert_eq!(span, size, "{name} size");
}

#[test]
fn camera_uniform_matches_wgsl_layout() {
    let pairs = [
        ("view_proj", offset_of!(CameraUniform, view_proj)),
        ("camera_pos", offset_of!(CameraUniform, camera_pos)),
        ("time", offset_of!(CameraUniform, time)),
        ("fog", offset_of!(CameraUniform, fog)),
        ("clusters", offset_of!(CameraUniform, clusters)),
        ("prev_view_proj", offset_of!(CameraUniform, prev_view_proj)),
        ("stack", offset_of!(CameraUniform, stack)),
        ("inv_view_proj", offset_of!(CameraUniform, inv_view_proj)),
        ("ssr", offset_of!(CameraUniform, ssr)),
        ("ssil", offset_of!(CameraUniform, ssil)),
        ("lod", offset_of!(CameraUniform, lod)),
        ("volumetric", offset_of!(CameraUniform, volumetric)),
        ("view", offset_of!(CameraUniform, view)),
    ];
    assert_layout("CameraUniforms", &pairs, size_of::<CameraUniform>());
    assert_eq!(size_of::<CameraUniform>(), 400);
}

#[test]
fn lighting_uniform_matches_wgsl_layout() {
    let pairs = [
        ("sky", offset_of!(LightingUniform, sky)),
        ("panorama", offset_of!(LightingUniform, panorama)),
        ("dir_lights", offset_of!(LightingUniform, dir_lights)),
        (
            "num_dir_lights",
            offset_of!(LightingUniform, num_dir_lights),
        ),
        ("sky_textured", offset_of!(LightingUniform, sky_textured)),
        (
            "baked_specular",
            offset_of!(LightingUniform, baked_specular),
        ),
        (
            "num_baked_dir_lights",
            offset_of!(LightingUniform, num_baked_dir_lights),
        ),
        ("refl_probes", offset_of!(LightingUniform, refl_probes)),
    ];
    assert_layout("LightingUniforms", &pairs, size_of::<LightingUniform>());
    let ambient = [
        ("intensity", offset_of!(AmbientLightUniform, intensity)),
        (
            "gradient_sky",
            offset_of!(AmbientLightUniform, gradient_sky),
        ),
        ("mode", offset_of!(AmbientLightUniform, mode)),
        (
            "gradient_equator",
            offset_of!(AmbientLightUniform, gradient_equator),
        ),
        (
            "gradient_ground",
            offset_of!(AmbientLightUniform, gradient_ground),
        ),
        ("sky_sh", offset_of!(AmbientLightUniform, sky_sh)),
    ];
    assert_layout("AmbientLight", &ambient, size_of::<AmbientLightUniform>());
}

#[test]
fn reflection_probe_matches_wgsl_layout() {
    let probe = [
        ("mip_base", offset_of!(ReflectionProbeUniform, mip_base)),
        ("box_min", offset_of!(ReflectionProbeUniform, box_min)),
        ("mip_count", offset_of!(ReflectionProbeUniform, mip_count)),
        ("box_max", offset_of!(ReflectionProbeUniform, box_max)),
        ("layer", offset_of!(ReflectionProbeUniform, layer)),
        ("params", offset_of!(ReflectionProbeUniform, params)),
        ("irradiance", offset_of!(ReflectionProbeUniform, irradiance)),
        ("rotation", offset_of!(ReflectionProbeUniform, rotation)),
        ("shape", offset_of!(ReflectionProbeUniform, shape)),
    ];
    assert_layout(
        "ReflectionProbe",
        &probe,
        size_of::<ReflectionProbeUniform>(),
    );
}

#[test]
fn local_light_matches_wgsl_layout() {
    let pairs = [
        ("range", offset_of!(LocalLight, range)),
        ("color", offset_of!(LocalLight, color)),
        ("intensity", offset_of!(LocalLight, intensity)),
        ("direction", offset_of!(LocalLight, direction)),
        ("kind", offset_of!(LocalLight, kind)),
        ("outer_cone", offset_of!(LocalLight, outer_cone)),
        ("shadow", offset_of!(LocalLight, shadow)),
        ("shadow_fade", offset_of!(LocalLight, shadow_fade)),
        ("near", offset_of!(LocalLight, near)),
    ];
    assert_layout("LocalLight", &pairs, size_of::<LocalLight>());
}

#[test]
fn shadow_tile_matches_wgsl_layout() {
    let pairs = [
        ("view_proj", offset_of!(ShadowTile, view_proj)),
        ("rect", offset_of!(ShadowTile, rect)),
        ("params", offset_of!(ShadowTile, params)),
    ];
    assert_layout("ShadowTile", &pairs, size_of::<ShadowTile>());
}

#[test]
fn gpu_decal_matches_wgsl_layout() {
    let pairs = [
        ("world_to_decal", offset_of!(GpuDecal, world_to_decal)),
        ("right", offset_of!(GpuDecal, right)),
        ("up", offset_of!(GpuDecal, up)),
        ("forward", offset_of!(GpuDecal, forward)),
        ("color", offset_of!(GpuDecal, color)),
        ("surface", offset_of!(GpuDecal, surface)),
        ("fade", offset_of!(GpuDecal, fade)),
        ("layers", offset_of!(GpuDecal, layers)),
    ];
    assert_layout("Decal", &pairs, size_of::<GpuDecal>());
}
