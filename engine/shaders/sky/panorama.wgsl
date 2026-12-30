// The panorama under the scene's exposure, rotation and tint, for every pass that samples the
// file: `skybox.wgsl` and `sky/prefilter.wgsl`. The ambient's are `SkyboxSettings::lit`'s.
// `look` is `render::gpu::uniforms::panorama`: rgb the tint times the exposure, w the rotation in
// turns.

#define_import_path sky::panorama

#import common::equirect_uv

// A turn of the sky about +Y is a shift of `u`, which the panorama's sampler wraps.
fn panorama_uv(look: vec4<f32>, dir: vec3<f32>) -> vec2<f32> {
    let uv = equirect_uv(dir);
    return vec2<f32>(uv.x + look.w, uv.y);
}

// Held to a half float's largest: an infinity in a target spreads through every blur after it.
fn panorama_light(look: vec4<f32>, texel: vec3<f32>) -> vec3<f32> {
    return min(texel * look.rgb, vec3<f32>(65504.0));
}
