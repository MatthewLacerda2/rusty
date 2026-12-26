// What SSIL's passes read of the frame, and of the surface cache where it lights the same view.

#define_import_path postfx::ssil_frame

#import lighting::screen_space::{screen_uv, View}
#import surface_cache::band::cell_over

struct SsilParams {
    inv_view_proj: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    prev_view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    camera_fwd: vec4<f32>,
    prev_camera_pos: vec4<f32>,
    // `ssil::SsilUniform` says what each `w` and these hold; the radius is in world units.
    params: vec4<f32>,
    beside: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> p: SsilParams;
@group(0) @binding(1)
var t_depth: texture_depth_2d;
// The surface cache's light on this frame, at the scene's size. a: the share it stands for.
@group(0) @binding(10)
var t_cached: texture_2d<f32>;

fn view() -> View {
    return View(p.inv_view_proj, p.view_proj, p.camera_pos.xyz, p.camera_fwd.xyz);
}

fn prev_uv(P: vec3<f32>) -> vec2<f32> {
    let prev = View(p.inv_view_proj, p.prev_view_proj, p.prev_camera_pos.xyz, p.camera_fwd.xyz);
    return screen_uv(prev, P);
}

// Beside the cache each texel keeps, in alpha, the share of its light that was gathered as without
// one: over the whole radius, with every bounce. How far two such texels hold the same light: a
// lightmapped floor's never enters a mean over the cached one beside it.
fn alike(whole: f32, other: f32) -> f32 {
    return saturate(1.5 - 4.0 * abs(whole - other));
}

fn cell_at(P: vec3<f32>) -> f32 {
    let cache = p.beside;
    return cell_over(P - p.camera_pos.xyz, cache.x, i32(cache.y), i32(cache.z));
}

// The volume's where the cache lights nothing, a cell of it where it does.
fn reach_at(P: vec3<f32>, cached: f32) -> f32 {
    if (cached == 0.0) {
        return p.params.x;
    }
    return mix(p.params.x, min(p.params.x, cell_at(P)), cached);
}
