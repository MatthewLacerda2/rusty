// A point or spot light's shadow in the forward pass: its atlas tile, PCF, and its shadow's
// fade distance. `fs_main` in `shader.wgsl` multiplies each local light by it, through
// `forward::shadowmask`.

#define_import_path forward::local_shadow

#import common::{LocalLight, NO_SHADOW, local_shadow_fade, local_shadow_tile, sample_local_shadow}
#import forward::bindings::{camera, s_shadow, shadow_tiles, t_shadow_atlas}

// How lit `world` (normal `N`) is by `light`, in two parts: the atlas's PCF
// visibility (x) and how much of it the camera samples (y, the fade). With no tile
// or past the fade it is (1, 0) and costs no tap (the fade is uniform per light).
// `forward::shadowmask::local_mixed_shadow` blends x toward lit by y, and under a
// shadowmask meets the baked shadow there.
fn local_shadow_parts(light: LocalLight, world: vec3<f32>, N: vec3<f32>) -> vec2<f32> {
    let tile = local_shadow_tile(light, world);
    if (tile == NO_SHADOW) {
        return vec2<f32>(1.0, 0.0);
    }
    let fade = local_shadow_fade(light, camera.camera_pos);
    if (fade <= 0.0) {
        return vec2<f32>(1.0, 0.0);
    }
    let lit = sample_local_shadow(shadow_tiles[tile], t_shadow_atlas, s_shadow, light.position, world, N);
    return vec2<f32>(lit, fade);
}
