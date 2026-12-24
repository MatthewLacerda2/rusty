#define_import_path surface_cache::cache

// `postfx::effects::surface_cache`'s patches: each one side of a
// world grid's cell, found through a table over the cells around the camera, which wraps as it
// moves. Positions here are the world's less `cache.origin`, so a floating-origin shift moves
// no patch out of its cell.

#import lighting::screen_space::View

struct CacheParams {
    inv_view_proj: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    // w: a cell in metres.
    eye: vec4<f32>,
    forward: vec4<f32>,
    origin: vec4<f32>,
    // xyz: the least cell of the region, w: how many it spans along each axis (a power of two).
    corner: vec4<i32>,
    // xy: the candidates across and down, z: the pixels along a candidate's tile, w: which of
    // them this frame reads.
    grid: vec4<u32>,
    frame: u32,
    // Frames unseen.
    keep: u32,
    // Per patch per frame.
    rays: u32,
    // The least share a frame gives a patch's recent light.
    blend: f32,
    // x: intensity, y: pixels along a gathered texel, z: the least share `light` takes.
    screen: vec4<f32>,
};

@group(0) @binding(0) var<uniform> cache: CacheParams;
@group(0) @binding(1) var t_depth: texture_depth_2d;

const NONE: u32 = 0xffffffffu;

// Lights: L1 irradiance over pi, a channel each (`lighting::sh::sh1_irradiance`).
struct Patch {
    position: vec3<f32>,
    // The last frame seen, 0 never.
    seen: u32,
    normal: vec3<f32>,
    // Frames of rays.
    blended: u32,
    cell: vec3<i32>,
    side: u32,
    light: array<vec4<f32>, 3>,
    recent: array<vec4<f32>, 3>,
    // rgb: a frame's light about the recent, w: frames `light` holds.
    variance: vec4<f32>,
    // By quarter of the hemisphere: its brightest ray's number, light, and all its like bring.
    watched: vec4<u32>,
    brought: vec4<f32>,
    carried: vec4<f32>,
    // A dimmer ray's: number, bits.
    dimmer: vec4<u32>,
};

struct Key {
    cell: vec3<i32>,
    side: u32,
};

fn view() -> View {
    return View(cache.inv_view_proj, cache.view_proj, cache.eye.xyz, cache.forward.xyz);
}

// 0 to 5: +x -x +y -y +z -z.
fn side_of(n: vec3<f32>) -> u32 {
    let a = abs(n);
    var axis = 2u;
    if (a.x >= a.y && a.x >= a.z) {
        axis = 0u;
    } else if (a.y >= a.z) {
        axis = 1u;
    }
    return axis * 2u + u32(n[axis] < 0.0);
}

// Cells off the surface it is read at: floors on boundaries would else fall either way.
const OFF_SURFACE: f32 = 0.25;

fn key_at(position: vec3<f32>, n: vec3<f32>) -> Key {
    return Key(vec3<i32>(floor(position / cache.eye.w + n * OFF_SURFACE)), side_of(n));
}

// `NONE` outside the region.
fn entry_of(k: Key) -> u32 {
    let across = cache.corner.w;
    let at = k.cell - cache.corner.xyz;
    if (any(at < vec3<i32>(0)) || any(at >= vec3<i32>(across))) {
        return NONE;
    }
    let w = vec3<u32>(k.cell & vec3<i32>(across - 1));
    let n = u32(across);
    return ((w.z * n + w.y) * n + w.x) * 6u + k.side;
}

fn kept(seen: u32) -> bool {
    return seen != 0u && cache.frame - seen <= cache.keep;
}

// An entry outlives its patch.
fn answers(p: Patch, k: Key) -> bool {
    return kept(p.seen) && p.side == k.side && all(p.cell == k.cell);
}
