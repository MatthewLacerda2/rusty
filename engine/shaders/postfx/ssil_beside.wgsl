// SSIL's light beside the surface cache: a patch holds the mean of the light about it, that of near
// surfaces too, so all there is to add is how far a point's own differs from the mean over a patch.
// The pair is then as bright as the cache alone. It may be below zero.

#import depth
#import fullscreen
#import lighting::screen_space::{bilateral_upsample, depth_weight, load_depth, screen_uv, tangents, texel_depth, view_depth, world_at, world_px}
#import postfx::ssil_frame::{alike, cell_at, p, t_depth, view}

@group(0) @binding(2) var t_in: texture_2d<f32>;
// This frame's. a: as `ssil_frame::alike` says.
@group(0) @binding(4) var t_normal: texture_2d<f32>;

@vertex
fn vs_fullscreen(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen::triangle(i);
}

const LEVEL_TAPS: u32 = 24u;
// Of the detail found. A gather that ends a patch away falls off faster than the light does: a
// third came closest to a picture of 6 cm patches, the whole farther than none (on lavapipe).
const DETAIL: f32 = 0.33;
// The taps' weight (12 on an open floor) at which their mean is trusted whole.
const SURE: f32 = 3.0;
// Under which the texel's normal is of no surface about it, as in a crease.
const LONE: f32 = 0.6;
// Of a cell: a tap farther from where it was sought is another surface's.
const OFF_SURFACE: f32 = 0.25;

fn kept_normal(t: vec2<i32>) -> vec4<f32> {
    let last = vec2<i32>(textureDimensions(t_normal)) - 1;
    let kept = textureLoad(t_normal, clamp(t, vec2<i32>(0), last), 0);
    return vec4<f32>(kept.xyz * 2.0 - 1.0, kept.a);
}

// Over the texels gathered alike.
@fragment
fn fs_blur(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let step = i32(p.params.w);
    let t = vec2<i32>(frag.xy);
    let d = load_depth(t_depth, t * step);
    if (depth::is_sky(d)) {
        return vec4<f32>(0.0);
    }
    let v = view();
    let center = view_depth(v, world_at(t_depth, v, t * step, d));
    let whole = textureLoad(t_in, t, 0).a;
    let last = vec2<i32>(textureDimensions(t_in)) - 1;
    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    for (var y = -3; y <= 3; y = y + 1) {
        for (var x = -3; x <= 3; x = x + 1) {
            let tap = clamp(t + vec2<i32>(x, y), vec2<i32>(0), last);
            let c = textureLoad(t_in, tap, 0);
            let w = depth_weight(texel_depth(t_depth, v, tap, step), center) * alike(whole, c.a);
            sum += c.rgb * w;
            weight += w;
        }
    }
    return vec4<f32>(sum / max(weight, 1e-4), whole);
}

// a: the share the texel is sure of: on a lone one, what was gathered whole.
@fragment
fn fs_level(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let step = i32(p.params.w);
    let t = vec2<i32>(frag.xy);
    let own = textureLoad(t_in, t, 0).rgb;
    let d = load_depth(t_depth, t * step);
    if (depth::is_sky(d)) {
        return vec4<f32>(0.0);
    }
    let v = view();
    let P = world_at(t_depth, v, t * step, d);
    let kept = kept_normal(t);
    if (kept.a == 1.0) {
        return vec4<f32>(own, 1.0);
    }
    let N = kept.xyz;
    let cached = 1.0 - kept.a;
    let tb = tangents(normalize(N));
    let wide = cell_at(P);
    let dims = vec2<f32>(textureDimensions(t_in));
    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    for (var i = 0u; i < LEVEL_TAPS; i = i + 1u) {
        let r = sqrt((f32(i) + 0.5) / f32(LEVEL_TAPS));
        // Never turned by the pixel: no blur follows to take that grain out.
        let phi = f32(i) * 2.39996323;
        let S = P + (tb[0] * cos(phi) + tb[1] * sin(phi)) * (r * wide);
        let uv = screen_uv(v, S);
        if (uv.x < 0.0) {
            continue;
        }
        let at = vec2<i32>(uv * dims);
        let Q = world_px(t_depth, v, at * step);
        let there = kept_normal(at);
        if (dot(there.xyz, N) < 0.8 || distance(Q, S) > OFF_SURFACE * wide) {
            continue;
        }
        let w = (1.0 - 0.75 * r) * alike(kept.a, there.a);
        sum += textureLoad(t_in, at, 0).rgb * w;
        weight += w;
    }
    if (weight < LONE) {
        return vec4<f32>(own * (1.0 - cached), 1.0 - cached);
    }
    let detail = (own - sum / max(weight, 1e-3)) * saturate(weight / SURE);
    // As strong as the light it corrects.
    return vec4<f32>(mix(own, DETAIL * p.beside.w * detail, cached), 1.0);
}

// Fills what `up` lacks, or a crease shows dark specks: from cached texels near, never lightmapped.
fn about_crease(px: vec2<i32>, step: i32, center: f32, up: vec4<f32>) -> vec3<f32> {
    let v = view();
    let last = vec2<i32>(textureDimensions(t_in)) - 1;
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < 9; i = i + 1) {
        let tap = clamp(px / step + vec2<i32>(i % 3, i / 3) - 1, vec2<i32>(0), last);
        let w = depth_weight(texel_depth(t_depth, v, tap, step), center) * alike(0.0, kept_normal(tap).a);
        sum += textureLoad(t_in, tap, 0) * w;
    }
    return up.rgb + sum.rgb * ((1.0 - up.a) / max(sum.a, 0.2));
}

@fragment
fn fs_upsample(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let step = i32(p.params.w);
    let px = vec2<i32>(frag.xy);
    let d = load_depth(t_depth, px);
    if (depth::is_sky(d)) {
        return vec4<f32>(0.0);
    }
    let v = view();
    let center = view_depth(v, world_at(t_depth, v, px, d));
    let up = bilateral_upsample(t_depth, v, t_in, px, step, center);
    let whole = bilateral_upsample(t_depth, v, t_normal, px, step, center).a;
    if (up.a < 0.9) {
        return vec4<f32>(about_crease(px, step, center, up), whole);
    }
    return vec4<f32>(up.rgb, whole);
}
