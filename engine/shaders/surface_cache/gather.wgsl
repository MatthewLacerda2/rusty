// The surface cache on screen, at a part of the scene's resolution: each texel gathers the
// patches around its point, then `surface_cache/filter.wgsl` blurs and enlarges what it wrote.

#import depth
#import fullscreen
#import lighting::screen_space::{load_depth, view_depth, world_at}
#import surface_cache::cache::{cache, HALF_MOST, t_depth, view}
#import surface_cache::fit::{fits, level, open_to}
#import surface_cache::patch::{alive, belongs, CHAIN, luma_bands, Patch, shown, trust}
#import surface_cache::rings::{cell_size, entry_of, Key, NONE, OFF_SURFACE, ring_at, share_of, SIDES}
#import surface_cache::steady::steady_normal

@group(1) @binding(0) var<storage, read> entries: array<u32>;
@group(1) @binding(1) var<storage, read> patches: array<Patch>;

// Off the square of the normal along a side: a flat wall reads one side's patches only.
const SIDE_FLOOR: f32 = 0.1;
// Of the weight found: a surface wholly patched is past 1, whatever its place in a cell.
const COVERED: f32 = 8.0;

// Mirrored by `filter.wgsl`'s `t_light`, `t_surface` and `t_leaning`.
struct Gathered {
    // rgb: E / pi times a, a: the share of the indirect light it stands for.
    @location(0) light: vec4<f32>,
    // xyz: the normal, zero at a crease, w: the view depth, 0 where there is no surface.
    @location(1) surface: vec4<f32>,
    // `patch::luma_bands` times `light`'s a.
    @location(2) leaning: vec4<f32>,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen::triangle(i);
}

struct Sum {
    // Times the weight, which leans to the patches on the surface itself.
    light: vec3<f32>,
    leaning: vec4<f32>,
    weight: f32,
    // Of the patches found, then of how far each is to be trusted.
    found: f32,
    trusted: f32,
};

// Of the light, too little to look for.
const SPENT: f32 = 0.004;

// Adds the eight cells of a ring around `at` on one side, trilinear. `thin`: every patch there.
fn gather_side(sum: ptr<function, Sum>, ring: u32, side: u32, share: f32, at: vec3<f32>, n: vec3<f32>, thin: bool) {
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
        var held = entries[entry];
        let t = mix(1.0 - f, f, vec3<f32>(o));
        for (var k = 0u; k < CHAIN && held != 0u; k++) {
            let p = patches[held - 1u];
            if (!belongs(p, key)) {
                break;
            }
            held = p.next;
            let facing = select(n, p.normal, thin);
            let w = share * t.x * t.y * t.z * select(fits(p, at, n), open_to(p, at), thin);
            if (w <= 0.0 || !alive(p)) {
                continue;
            }
            let trusted = w * trust(p);
            let own = trusted * select(level(p, at, n), 1.0, thin);
            (*sum).light += shown(p, facing) * own;
            (*sum).leaning += luma_bands(p) * own;
            (*sum).weight += own;
            (*sum).found += w;
            (*sum).trusted += trusted;
        }
    }
}

@fragment
fn fs_gather(@builtin(position) frag: vec4<f32>) -> Gathered {
    let px = vec2<i32>(frag.xy) * i32(cache.screen.y);
    let d = load_depth(t_depth, px);
    if (depth::is_sky(d)) {
        return Gathered(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0));
    }
    let v = view();
    let world = world_at(t_depth, v, px, d);
    var n = steady_normal(px);
    let surface = vec4<f32>(n, view_depth(v, world));
    // A crease, or a pipe among pipes: it takes what about it faces the eye, which `filter.wgsl`
    // reads only where nothing near is surer.
    let thin = dot(n, n) == 0.0;
    if (thin) {
        n = normalize(v.eye - world);
    }
    let at = world - cache.origin.xyz;
    var light = vec3<f32>(0.0);
    var leans = vec4<f32>(0.0);
    // What the rings so far leave to the next: a band, a hole, a patch too new to trust.
    var left = 1.0;
    for (var ring = ring_at(at); ring < cache.rings && left > SPENT; ring++) {
        var sum = Sum(vec3<f32>(0.0), vec4<f32>(0.0), 0.0, 0.0, 0.0);
        for (var axis = 0u; axis < 3u; axis++) {
            let share = n[axis] * n[axis] - SIDE_FLOOR;
            if (share > 0.0) {
                gather_side(&sum, ring, axis * 2u + u32(n[axis] < 0.0), share, at, n, thin);
            }
        }
        let old = sum.trusted / max(sum.found, 1e-6);
        let own = left * share_of(ring, at) * saturate(sum.found * COVERED) * old;
        light += min(sum.light / max(sum.weight, 1e-9), vec3<f32>(HALF_MOST)) * own;
        leans += clamp(sum.leaning / max(sum.weight, 1e-9), vec4<f32>(-HALF_MOST), vec4<f32>(HALF_MOST)) * own;
        left -= own;
    }
    return Gathered(vec4<f32>(light, 1.0 - left), surface, leans);
}
