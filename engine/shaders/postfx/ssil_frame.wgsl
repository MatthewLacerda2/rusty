// What SSIL's passes read of the frame, and of the surface cache where it lights the same view.

#define_import_path postfx::ssil_frame

#import lighting::screen_space::{screen_uv, View}
#import surface_cache::band::share_at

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

// How far the cache lights the surface at `P`, the pixel `px`: not where it has a lightmap, as
// `source`, last frame's, says.
fn cache_share(source: texture_2d<f32>, px: vec2<i32>, P: vec3<f32>) -> f32 {
    if (p.beside.x == 0.0) {
        return 0.0;
    }
    let was = prev_uv(P);
    var reads = 1.0;
    if (was.x >= 0.0) {
        reads = textureLoad(source, vec2<i32>(was * vec2<f32>(textureDimensions(source))), 0).a;
    }
    return saturate(textureLoad(t_cached, px, 0).a) * reads;
}

// Metres along the cache's cell at `P`, from one ring's to the next's as its light goes.
fn cell_at(P: vec3<f32>) -> f32 {
    let last = i32(p.beside.y) - 1;
    var size = p.beside.x * f32(1 << u32(last));
    for (var ring = last - 1; ring >= 0; ring = ring - 1) {
        let own = p.beside.x * f32(1 << u32(ring));
        size = mix(size, own, share_at((P - p.camera_pos.xyz) / own, i32(p.beside.z)));
    }
    return size;
}

// The volume's where the cache lights nothing, a cell of it where it does.
fn reach_at(P: vec3<f32>, cached: f32) -> f32 {
    if (cached == 0.0) {
        return p.params.x;
    }
    return mix(p.params.x, min(p.params.x, cell_at(P)), cached);
}
