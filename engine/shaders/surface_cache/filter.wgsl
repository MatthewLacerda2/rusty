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
fn fs_blur(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let at = vec2<i32>(frag.xy);
    let s = textureLoad(t_surface, at, 0);
    if (s.w <= 0.0) {
        return vec4<f32>(0.0);
    }
    let last = vec2<i32>(textureDimensions(t_light)) - 1;
    var sum = vec4<f32>(0.0);
    var weight = 0.0;
    for (var y = -REACH; y <= REACH; y++) {
        for (var x = -REACH; x <= REACH; x++) {
            let tap = clamp(at + vec2<i32>(x, y), vec2<i32>(0), last);
            let w = same(textureLoad(t_surface, tap, 0), s);
            sum += textureLoad(t_light, tap, 0) * w;
            weight += w;
        }
    }
    // Creases alone about it.
    if (weight < 0.05) {
        return textureLoad(t_light, at, 0);
    }
    return sum / weight;
}

// Off a texel's plane, as a share of the way to it, at which `beside_crease` leaves it.
const ON_PLANE: f32 = 0.03;
// What a texel on the pixel's plane counts for when it faces square to the pixel's normal `n`:
// hard by a corner the pixel lies on both planes. Not nothing, as on a surface too thin to rebuild
// a normal from, `n` may be of neither.
const SQUARE: f32 = 0.1;

// Every texel at hand may be blurred from both sides of a crease: the mean of the texels past it
// whose plane the pixel lies on, else `without`. `f`: the pixel, in texels.
fn beside_crease(f: vec2<f32>, world: vec3<f32>, n: vec3<f32>, without: vec4<f32>) -> vec4<f32> {
    let v = view();
    let last = vec2<i32>(textureDimensions(t_light)) - 1;
    let middle = vec2<i32>(round(f));
    var sum = vec4<f32>(0.0);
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
            sum += textureLoad(t_light, tap, 0) * w;
            weight += w;
        }
    }
    return select(sum / max(weight, 1e-6), without, weight < 1e-3);
}

// The least weight at which a pixel's four texels answer for it.
const SURE: f32 = 0.3;

@fragment
fn fs_enlarge(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let px = vec2<i32>(frag.xy);
    let d = load_depth(t_depth, px);
    if (depth::is_sky(d)) {
        return vec4<f32>(0.0);
    }
    let v = view();
    let world = world_at(t_depth, v, px, d);
    let s = vec4<f32>(surface_normal(px, world), view_depth(v, world));
    // Texel `t` was gathered at pixel `t * step`.
    let f = vec2<f32>(px) / cache.screen.y;
    let fr = fract(f);
    let last = vec2<i32>(textureDimensions(t_light)) - 1;
    var sum = vec4<f32>(0.0);
    var weight = 0.0;
    var nearest = vec4<f32>(0.0);
    var nearest_gap = 3.4e38;
    for (var i = 0; i < 4; i++) {
        let o = vec2<i32>(i & 1, i >> 1u);
        let tap = min(vec2<i32>(f) + o, last);
        let surface = textureLoad(t_surface, tap, 0);
        let c = textureLoad(t_light, tap, 0);
        let b = mix(1.0 - fr, fr, vec2<f32>(o));
        let w = b.x * b.y * same(surface, s);
        sum += c * w;
        weight += w;
        let gap = abs(surface.w - s.w);
        if (surface.w > 0.0 && c.a > 0.0 && gap < nearest_gap) {
            nearest_gap = gap;
            nearest = c;
        }
    }
    var c = sum / max(weight, 1e-6);
    if (weight < SURE) {
        // On a surface too thin to have a texel, the closest in depth that found light answers.
        c = beside_crease(f, world, s.xyz, nearest);
    }
    return vec4<f32>(min(c.rgb * cache.screen.x, vec3<f32>(HALF_MOST)), c.a);
}
