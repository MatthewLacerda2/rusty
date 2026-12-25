// The surface cache on screen, at a part of the scene's resolution: each texel gathers the
// patches around its point, then `surface_cache/filter.wgsl` blurs and enlarges what it wrote.

#import depth
#import fullscreen
#import lighting::screen_space::{load_depth, view_depth, world_at}
#import surface_cache::cache::{cache, HALF_MOST, t_depth, view}
#import surface_cache::patch::{answers, fits, Patch, shown, trust}
#import surface_cache::rings::{cell_size, entry_of, Key, NONE, OFF_SURFACE, ring_at, RINGS, share_of, SIDES}
#import surface_cache::steady::steady_normal

@group(1) @binding(0) var<storage, read> entries: array<u32>;
@group(1) @binding(1) var<storage, read> patches: array<Patch>;

// A side takes part by the square of the normal along it, less this, so a curve fades from one
// side's patches to the next's and a flat wall reads one side's only.
const SIDE_FLOOR: f32 = 0.1;
// Of the weight found: a surface wholly patched is past 1, whatever its place in a cell.
const COVERED: f32 = 8.0;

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

struct Sum {
    // Times the weight.
    light: vec3<f32>,
    // Of the patches found, then of how far each is to be trusted.
    found: f32,
    trusted: f32,
};

// Adds the eight cells of a ring around `at` on one side, trilinear.
fn gather_side(sum: ptr<function, Sum>, ring: u32, side: u32, share: f32, at: vec3<f32>, n: vec3<f32>) {
    let cell = at / cell_size(ring) + n * OFF_SURFACE - 0.5;
    let base = floor(cell);
    let f = cell - base;
    for (var i = 0u; i < 8u; i++) {
        let o = vec3<u32>(i & 1u, (i >> 1u) & 1u, i >> 2u);
        let key = Key(vec3<i32>(base) + vec3<i32>(o), ring * SIDES + side);
        let entry = entry_of(key);
        if (entry == NONE) {
            continue;
        }
        let held = entries[entry];
        if (held == 0u || !answers(patches[held - 1u], key)) {
            continue;
        }
        let t = mix(1.0 - f, f, vec3<f32>(o));
        let w = share * t.x * t.y * t.z * fits(patches[held - 1u], at, n);
        let trusted = w * trust(patches[held - 1u]);
        (*sum).light += shown(patches[held - 1u], n) * trusted;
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
    let finest = ring_at(at);
    let own = share_of(finest, at);
    if (own <= 0.0) {
        return Gathered(vec4<f32>(0.0), surface);
    }
    let last = finest + 1u == RINGS;
    var sum = Sum(vec3<f32>(0.0), 0.0, 0.0);
    // The finest ring there, then in its band the next.
    for (var i = 0u; i < 6u; i++) {
        let axis = i % 3u;
        let next = i / 3u;
        let ring_share = select(1.0 - own, own, next == 0u);
        if (next == 1u && (last || own >= 1.0)) {
            break;
        }
        let share = n[axis] * n[axis] - SIDE_FLOOR;
        if (share > 0.0) {
            let side = axis * 2u + u32(n[axis] < 0.0);
            gather_side(&sum, finest + next, side, share * ring_share, at, n);
        }
    }
    let old = sum.trusted / max(sum.found, 1e-6);
    let share = saturate(sum.found * COVERED) * old * select(1.0, own, last);
    let light = min(sum.light / max(sum.trusted, 1e-6), vec3<f32>(HALF_MOST));
    return Gathered(vec4<f32>(light * share, share), surface);
}
