#define_import_path surface_cache::fit

// Which patches may light a point, and which of them best.

#import surface_cache::patch::Patch
#import surface_cache::rings::{cell_size, ring_of}
#import surface_cache::walls::passes

// Metres between its plane and the one at `at`: none along a round surface, whose normals turn
// with it.
fn apart(p: Patch, at: vec3<f32>, n: vec3<f32>) -> f32 {
    return abs(dot(p.position - at, p.normal + n)) * 0.5;
}

// Whether no wall about it stands between.
fn open_to(p: Patch, at: vec3<f32>) -> f32 {
    return passes(p.walls, p.side, (at - p.position) / cell_size(ring_of(p.side)));
}

// By how much it lies near the plane at `at` and faces its way, with no wall between: whether it
// may light it at all.
fn fits(p: Patch, at: vec3<f32>, n: vec3<f32>) -> f32 {
    let facing = saturate(dot(p.normal, n));
    let near = 1.0 - smoothstep(0.5, 1.0, apart(p, at, n) / cell_size(ring_of(p.side)));
    return near * facing * facing * open_to(p, at);
}

// Metres off its plane at which a patch gives way to one that lies on it: a window's recess is
// 0.1 or deeper, in cells of up to 4.
const LEVEL: f32 = 0.08;

// How far it is to be preferred among those that fit.
fn level(p: Patch, at: vec3<f32>, n: vec3<f32>) -> f32 {
    let off = apart(p, at, n) / LEVEL;
    let by = 1.0 / (1.0 + off * off);
    return by * by + 1e-3;
}

// Whether it is the patch of the very surface at `at`, which else asks for one of its own.
fn suits(p: Patch, at: vec3<f32>, n: vec3<f32>) -> bool {
    return dot(p.normal, n) > 0.7 && apart(p, at, n) < 1.5 * LEVEL
        && open_to(p, at) > 0.0;
}
