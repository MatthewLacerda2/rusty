// What `surface_cache/gather.wgsl` wrote, blurred and brought up to the scene's size, neither
// crossing an edge of depth or normal. The forward pass reads the result
// (`forward::lighting::cached_light`).

#import depth
#import fullscreen
#import lighting::screen_space::{depth_weight, load_depth, view_depth, world_at, world_px}
#import surface_cache::cache::{cache, HALF_MOST, t_depth, view}
#import surface_cache::steady::surface_normal

@group(1) @binding(0) var t_light: texture_2d<f32>;
@group(1) @binding(1) var t_surface: texture_2d<f32>;
@group(1) @binding(2) var t_leaning: texture_2d<f32>;

struct Filtered {
    @location(0) light: vec4<f32>,
    // At last a lightmap's xyz.
    @location(1) leaning: vec4<f32>,
};

const NOTHING: Filtered = Filtered(vec4<f32>(0.0), vec4<f32>(0.0));

fn gathered(tap: vec2<i32>) -> Filtered {
    return Filtered(textureLoad(t_light, tap, 0), textureLoad(t_leaning, tap, 0));
}

fn plus(sum: Filtered, tap: vec2<i32>, w: f32) -> Filtered {
    let c = gathered(tap);
    return Filtered(sum.light + c.light * w, sum.leaning + c.leaning * w);
}

fn over(sum: Filtered, weight: f32) -> Filtered {
    return Filtered(sum.light / weight, sum.leaning / weight);
}

const REACH: i32 = 2;

@vertex
fn vs_fullscreen(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen::triangle(i);
}

fn creased(s: vec4<f32>) -> bool {
    return dot(s.xyz, s.xyz) == 0.0;
}

// How far the texel is of the surface with normal and view depth `s`. A crease gathered nothing
// sure to give, and takes from whatever is near it.
fn same(tap: vec4<f32>, s: vec4<f32>) -> f32 {
    if (tap.w <= 0.0 || creased(tap)) {
        return 0.0;
    }
    let facing = select(saturate(dot(tap.xyz, s.xyz)), 1.0, creased(s));
    return depth_weight(tap.w, s.w) * pow(facing, 4.0);
}

@fragment
fn fs_blur(@builtin(position) frag: vec4<f32>) -> Filtered {
    let at = vec2<i32>(frag.xy);
    let s = textureLoad(t_surface, at, 0);
    if (s.w <= 0.0) {
        return NOTHING;
    }
    let last = vec2<i32>(textureDimensions(t_light)) - 1;
    var sum = NOTHING;
    var weight = 0.0;
    for (var y = -REACH; y <= REACH; y++) {
        for (var x = -REACH; x <= REACH; x++) {
            let tap = clamp(at + vec2<i32>(x, y), vec2<i32>(0), last);
            let w = same(textureLoad(t_surface, tap, 0), s);
            sum = plus(sum, tap, w);
            weight += w;
        }
    }
    // Creases alone about it.
    if (weight < 0.05) {
        return gathered(at);
    }
    return over(sum, weight);
}

// Off a texel's plane, as a share of the way to it, at which `beside_crease` leaves it.
const ON_PLANE: f32 = 0.03;
// What a texel on the pixel's plane counts for when it faces square to the pixel's normal `n`:
// hard by a corner the pixel lies on both planes. Not nothing, as on a surface too thin to rebuild
// a normal from, `n` may be of neither.
const SQUARE: f32 = 0.1;

// Every texel at hand may be blurred from both sides of a crease: the mean of the texels past it
// whose plane the pixel lies on, else `without`. `f`: the pixel, in texels.
fn beside_crease(f: vec2<f32>, world: vec3<f32>, n: vec3<f32>, without: Filtered) -> Filtered {
    let v = view();
    let last = vec2<i32>(textureDimensions(t_light)) - 1;
    let middle = vec2<i32>(round(f));
    var sum = NOTHING;
    var weight = 0.0;
    for (var y = -REACH; y <= REACH; y++) {
        for (var x = -REACH; x <= REACH; x++) {
            let tap = clamp(middle + vec2<i32>(x, y), vec2<i32>(0), last);
            let surface = textureLoad(t_surface, tap, 0);
            if (surface.w <= 0.0 || creased(surface)) {
                continue;
            }
            let to = world_px(t_depth, v, tap * i32(cache.screen.y)) - world;
            let leaves = dot(to, surface.xyz) / (max(length(to), 1e-6) * ON_PLANE);
            let off = vec2<f32>(tap) - f;
            let faces = mix(SQUARE, 1.0, pow(saturate(dot(surface.xyz, n)), 4.0));
            let w = faces * exp(-leaves * leaves - 0.5 * dot(off, off));
            sum = plus(sum, tap, w);
            weight += w;
        }
    }
    if (weight < 1e-3) {
        return without;
    }
    return over(sum, weight);
}

// The least weight at which a pixel's four texels answer for it.
const SURE: f32 = 0.3;

@fragment
fn fs_enlarge(@builtin(position) frag: vec4<f32>) -> Filtered {
    let px = vec2<i32>(frag.xy);
    let d = load_depth(t_depth, px);
    if (depth::is_sky(d)) {
        return NOTHING;
    }
    let v = view();
    let world = world_at(t_depth, v, px, d);
    let s = vec4<f32>(surface_normal(px, world), view_depth(v, world));
    // Texel `t` was gathered at pixel `t * step`.
    let f = vec2<f32>(px) / cache.screen.y;
    let fr = fract(f);
    let last = vec2<i32>(textureDimensions(t_light)) - 1;
    var sum = NOTHING;
    var weight = 0.0;
    var nearest = NOTHING;
    var nearest_gap = 3.4e38;
    for (var i = 0; i < 4; i++) {
        let o = vec2<i32>(i & 1, i >> 1u);
        let tap = min(vec2<i32>(f) + o, last);
        let surface = textureLoad(t_surface, tap, 0);
        let c = gathered(tap);
        let b = mix(1.0 - fr, fr, vec2<f32>(o));
        let w = b.x * b.y * same(surface, s);
        sum = Filtered(sum.light + c.light * w, sum.leaning + c.leaning * w);
        weight += w;
        let gap = abs(surface.w - s.w);
        if (surface.w > 0.0 && c.light.a > 0.0 && gap < nearest_gap) {
            nearest_gap = gap;
            nearest = c;
        }
    }
    var c = over(sum, max(weight, 1e-6));
    if (weight < SURE) {
        // On a surface too thin to have a texel, the closest in depth that found light answers.
        c = beside_crease(f, world, s.xyz, nearest);
    }
    let light = vec4<f32>(min(c.light.rgb * cache.screen.x, vec3<f32>(HALF_MOST)), c.light.a);
    // `sh1_light` halves it.
    let toward = c.leaning.yzw / max(2.0 * c.leaning.x, 1e-6);
    return Filtered(light, vec4<f32>(toward, 0.0));
}
