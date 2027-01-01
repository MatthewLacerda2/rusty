#define_import_path surface_cache::cache

// What every pass of `postfx::effects::surface_cache` reads. Positions are the world's less
// `cache.origin`, so a floating-origin shift moves no patch out of its cell (`rings.wgsl`).

#import lighting::screen_space::View

struct CacheParams {
    inv_view_proj: mat4x4<f32>,
    view_proj: mat4x4<f32>,
    // w: a cell of the innermost ring in metres.
    eye: vec4<f32>,
    forward: vec4<f32>,
    origin: vec4<f32>,
    // By ring. xyz: its least cell, w: how many it spans along each axis (a power of two).
    corners: array<vec4<i32>, 6>,
    // xy: the candidates across and down, z: the pixels along a candidate's tile, w: which of
    // them this frame reads.
    grid: vec4<u32>,
    frame: u32,
    // Frames unseen.
    keep: u32,
    // Per frame, of a patch of the first ring in view.
    rays: u32,
    // The least share a frame gives a patch's recent light.
    blend: f32,
    // x: intensity, y: pixels along a gathered texel, z: the least share `light` takes, w: the
    // bounces light is followed for, 3 for all.
    screen: vec4<f32>,
    rings: u32,
    // `walls::passes`: of the way to a wall, what is still this side of it, and what is past it.
    hard_by: f32,
    past: f32,
    // Frames from one turn of a settled patch to the next.
    rest: u32,
};

#ifdef CACHE_LIT
// Beside a reflection's rays, whose group 0 is SSR's (`reflect.wgsl`).
@group(1) @binding(6) var<uniform> cache: CacheParams;
#else
@group(0) @binding(0) var<uniform> cache: CacheParams;
@group(0) @binding(1) var t_depth: texture_depth_2d;
#endif

fn view() -> View {
    return View(cache.inv_view_proj, cache.view_proj, cache.eye.xyz, cache.forward.xyz);
}

// The screen's targets are half floats, whose infinity a blur turns into a NaN.
const HALF_MOST: f32 = 65000.0;
