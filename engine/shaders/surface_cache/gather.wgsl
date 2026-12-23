// The surface cache on screen, at a part of the scene's resolution: each texel gathers the
// patches around its point, then `surface_cache/filter.wgsl` blurs and enlarges what it wrote.

#import depth
#import fullscreen
#import lighting::screen_space::{load_depth, view_depth, world_at}
#import lighting::sh::sh1_irradiance
#import surface_cache::cache::{answers, cache, entry_of, Key, NONE, OFF_SURFACE, Patch, t_depth, view}
#import surface_cache::steady::steady_normal

@group(1) @binding(0) var<storage, read> entries: array<u32>;
@group(1) @binding(1) var<storage, read> patches: array<Patch>;

// A side takes part by the square of the normal along it, less this, so a curve fades from one
// side's patches to the next's and a flat wall reads one side's only.
const SIDE_FLOOR: f32 = 0.1;
// Frames of rays, past its first, at which a patch weighs its whole: a new one is mostly noise.
const TRUSTED: f32 = 8.0;
// Of the weight found: a surface wholly patched is past 1, whatever its place in a cell.
const COVERED: f32 = 8.0;
// Metres inside the region's edge over which the light fades to the fallback.
const EDGE: f32 = 3.0;

// Mirrored by `filter.wgsl`'s `t_light` and `t_surface`.
struct Gathered {
    // rgb: E / pi times a, a: the share of the indirect light it stands for.
    @location(0) light: vec4<f32>,
    // xyz: the normal, zero at a crease, w: the view depth, 0 where there is no surface.
    @location(1) surface: vec4<f32>,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen::triangle(i);
}

// By how much the patch in `slot` lies on the plane at `at` and faces its way.
fn fits(slot: u32, at: vec3<f32>, n: vec3<f32>) -> f32 {
    let off = abs(dot(patches[slot].position - at, n)) / cache.eye.w;
    let facing = saturate(dot(patches[slot].normal, n));
    return (1.0 - smoothstep(0.5, 1.0, off)) * facing * facing;
}

struct Sum {
    // Times the weight.
    light: vec3<f32>,
    // Of the patches found, then of how far each is to be trusted.
    found: f32,
    trusted: f32,
};

// Adds the eight cells around `at` on one side, trilinear.
fn gather_side(sum: ptr<function, Sum>, side: u32, share: f32, at: vec3<f32>, n: vec3<f32>) {
    let cell = at / cache.eye.w + n * OFF_SURFACE - 0.5;
    let base = floor(cell);
    let f = cell - base;
    for (var i = 0u; i < 8u; i++) {
        let o = vec3<u32>(i & 1u, (i >> 1u) & 1u, i >> 2u);
        let key = Key(vec3<i32>(base) + vec3<i32>(o), side);
        let entry = entry_of(key);
        if (entry == NONE) {
            continue;
        }
        let held = entries[entry];
        if (held == 0u || !answers(patches[held - 1u], key)) {
            continue;
        }
        let t = mix(1.0 - f, f, vec3<f32>(o));
        let w = share * t.x * t.y * t.z * fits(held - 1u, at, n);
        let trusted = w * saturate((f32(patches[held - 1u].blended) - 1.0) / TRUSTED);
        (*sum).light += sh1_irradiance(patches[held - 1u].light, n) * trusted;
        (*sum).found += w;
        (*sum).trusted += trusted;
    }
}

@fragment
fn fs_gather(@builtin(position) frag: vec4<f32>) -> Gathered {
    let px = vec2<i32>(frag.xy) * i32(cache.screen.y);
    let d = load_depth(t_depth, px);
    if (depth::is_sky(d)) {
        return Gathered(vec4<f32>(0.0), vec4<f32>(0.0));
    }
    let v = view();
    let world = world_at(t_depth, v, px, d);
    let n = steady_normal(px);
    let surface = vec4<f32>(n, view_depth(v, world));
    if (dot(n, n) == 0.0) {
        return Gathered(vec4<f32>(0.0), surface);
    }
    let at = world - cache.origin.xyz;
    var sum = Sum(vec3<f32>(0.0), 0.0, 0.0);
    for (var axis = 0u; axis < 3u; axis++) {
        let share = n[axis] * n[axis] - SIDE_FLOOR;
        if (share > 0.0) {
            gather_side(&sum, axis * 2u + u32(n[axis] < 0.0), share, at, n);
        }
    }
    let away = abs(world - cache.eye.xyz);
    let inside = f32(cache.corner.w / 2 - 1) * cache.eye.w - max(away.x, max(away.y, away.z));
    let old = sum.trusted / max(sum.found, 1e-6);
    let share = saturate(sum.found * COVERED) * old * saturate(inside / EDGE);
    return Gathered(vec4<f32>(sum.light / max(sum.trusted, 1e-6) * share, share), surface);
}
