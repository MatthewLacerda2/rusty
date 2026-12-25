// Debug view modes (`rusty_core::view_mode`): what the forward pass writes instead of the lit
// colour, picked by `camera.view.x`, uniform across a draw, so `"Shaded"` pays one branch.
// Each mode is its own `forward/view_modes/<name>.wgsl`; `forward::view_modes::dispatch` is
// generated from the table at compose time (`rusty_shadergen::compose::view_modes`). This file
// gathers a pixel's `ViewInputs` once: a mode needing a new input adds it here, not in
// `shader.wgsl`.

#define_import_path forward::view_mode

#import common::DecalSurface
#import forward::bake_bits::{in_bake_clamped, lightmap_edge}
#import forward::bindings::{camera, lod_level_of, objects}
#import forward::layers
#import forward::sun_shadow::shadow_cascade
#import forward::mapping::MapCoords
#import forward::view_inputs::{SOURCE_NONE, ViewInputs}
#import forward::view_modes::dispatch

fn debug_view() -> bool {
    return camera.view.x != 0u;
}

// `LightmapDensity` reads the raw lightmap UV, unscaled by the bake's atlas placement, so a mesh
// never baked still shows its checker; every other mode reads the baked one.
const VIEW_LIGHTMAP_DENSITY: u32 = 15u;

fn lightmap_uv(baked: vec2<f32>, raw: vec2<f32>) -> vec2<f32> {
    return select(baked, raw, camera.view.x == VIEW_LIGHTMAP_DENSITY);
}

// The modes whose row is `white` shade a white, non-metal surface, keeping its normal and
// roughness.
fn lights_white() -> bool {
    return dispatch::white(camera.view.x);
}

// A lit surface's debug colour; `instance` is `VertexOutput::instance` and `uv` its raw lightmap
// UV (`lightmap_uv`). Takes derivatives (`base_mip`): call it in uniform control flow, as
// `debug_view()` is.
fn lit(surface: DecalSurface, N: vec3<f32>, V: vec3<f32>, emissive: vec3<f32>, ao: f32, direct: vec3<f32>, indirect: vec3<f32>, source: u32, lights: u32, at: vec3<f32>, maps: MapCoords, instance: vec3<u32>, uv: vec2<f32>) -> vec3<f32> {
    let facing = saturate(abs(dot(N, V)));
    let edge = lightmap_edge(objects[instance.x].in_bake);
    let density = vec4<f32>(uv, edge, f32(in_bake_clamped(objects[instance.x].in_bake)));
    let v = ViewInputs(surface.albedo, N, surface.metallic, surface.roughness, emissive, ao, direct, indirect, source, facing, f32(lights), shadow_cascade(at), layers::base_mip(maps), lod_level_of(instance.z), density);
    return dispatch::output(camera.view.x, v);
}

// An unlit surface: its colour is all it emits, and no light reaches it, so no lightmap density.
fn unlit(color: vec3<f32>, normal: vec3<f32>, at: vec3<f32>, maps: MapCoords, instance: vec3<u32>, uv: vec2<f32>) -> vec3<f32> {
    let none = vec3<f32>(0.0);
    let facing = saturate(abs(dot(normal, normalize(camera.camera_pos - at))));
    let v = ViewInputs(color, normal, 0.0, 1.0, color, 1.0, none, none, SOURCE_NONE, facing, 0.0, shadow_cascade(at), layers::base_mip(maps), lod_level_of(instance.z), vec4<f32>(uv, 0.0, 0.0));
    return dispatch::output(camera.view.x, v);
}
