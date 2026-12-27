// Godot 4's SSIL. `fs_source` is next frame's source: HDR colour times the bounce share the
// opaque pass wrote in alpha, block-averaged; the sky and a NaN add nothing. `fs_gather` reads
// it through last frame's view-projection over SSAO's hemisphere, where the surfaces face each
// other and nothing on screen stands between (`blocked`). Past one bounce, order `k` is last
// frame's order `k - 1` times what the surface there passes on (`ssil_alpha`); all after the
// gather sees the orders' sum. Texel `t` is full-resolution pixel `t * step`.

#import fullscreen
#import depth
#import numeric::finite3
#import lighting::ssil_alpha
#import postfx::ssil_frame::{p, prev_uv, reach_at, t_cached, t_depth, view}
#import lighting::screen_space::{bilateral_blur, bilateral_upsample, hemisphere, ign, load_depth, normal_at, radius_in_pixels, screen_uv, slope_bias, tangents, View, view_depth, world_at, world_px}

@group(0) @binding(2)
var t_in: texture_2d<f32>;
@group(0) @binding(3)
var t_prev: texture_2d<f32>;
@group(0) @binding(4)
var t_prev_normal: texture_2d<f32>;
@group(0) @binding(5)
var t_response: texture_2d<f32>;
// Last frame's.
@group(0) @binding(6)
var t_order_1: texture_2d<f32>;
@group(0) @binding(7)
var t_order_2: texture_2d<f32>;
@group(0) @binding(8)
var t_order_3: texture_2d<f32>;
@group(0) @binding(9)
var t_order_4: texture_2d<f32>;

const HISTORY: f32 = 0.9;
// Of the eye's distance.
const REJECT: f32 = 0.05;
// The least cosine (25°) to its history's normal.
const REJECT_TURN: f32 = 0.9;
// Off plane.
const REJECT_PLANE: f32 = 0.01;
// Shares of the point-to-sample segment.
const OCCLUSION_TAPS: array<f32, 3> = array<f32, 3>(0.3, 0.5, 0.7);

@vertex
fn vs_fullscreen(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return fullscreen::triangle(i);
}

// Black past `Rgba16Float`'s range: no NaN or infinity spreads.
fn finite(c: vec3<f32>) -> vec3<f32> {
    return select(vec3<f32>(0.0), c, finite3(c) && all(abs(c) <= vec3<f32>(65504.0)));
}

@fragment
fn fs_source(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let step = i32(p.params.w);
    let base = vec2<i32>(frag.xy) * step;
    let last = vec2<i32>(textureDimensions(t_in)) - 1;
    var sum = vec3<f32>(0.0);
    var paged = 0.0;
    var count = 0.0;
    for (var y = 0; y < step; y = y + 1) {
        for (var x = 0; x < step; x = x + 1) {
            let px = min(base + vec2<i32>(x, y), last);
            if (depth::is_sky(load_depth(t_depth, px))) {
                continue;
            }
            let c = textureLoad(t_in, px, 0);
            var share = c.a;
            if (p.beside.x > 0.0) {
                let b = ssil_alpha::unpack_share(c.a);
                share = b.share;
                paged += b.paged;
            }
            sum += finite(c.rgb * saturate(share));
            count += 1.0;
        }
    }
    return vec4<f32>(sum / max(count, 1.0), 1.0 - paged / max(count, 1.0));
}

struct Source {
    @location(0) light: vec4<f32>,
    @location(1) response: vec4<f32>,
};

@fragment
fn fs_source_and_response(@builtin(position) frag: vec4<f32>) -> Source {
    let step = i32(p.params.w);
    let base = vec2<i32>(frag.xy) * step;
    let last = vec2<i32>(textureDimensions(t_in)) - 1;
    var light = vec3<f32>(0.0);
    var response = vec3<f32>(0.0);
    var paged = 0.0;
    var count = 0.0;
    for (var y = 0; y < step; y = y + 1) {
        for (var x = 0; x < step; x = x + 1) {
            let px = min(base + vec2<i32>(x, y), last);
            if (depth::is_sky(load_depth(t_depth, px))) {
                continue;
            }
            let c = textureLoad(t_in, px, 0);
            let b = ssil_alpha::unpack(c.a, p.beside.x > 0.0);
            paged += b.paged;
            light += finite(c.rgb * b.share);
            response += b.response;
            count += 1.0;
        }
    }
    let texels = max(count, 1.0);
    return Source(vec4<f32>(light / texels, 1.0 - paged / texels), vec4<f32>(response / texels, 1.0));
}

// A pillar metres in front of the segment hides it from the eye, not from `P`: hence
// `thickness`.
fn blocked(v: View, P: vec3<f32>, Q: vec3<f32>, dims: vec2<f32>, bias: f32, thickness: f32) -> bool {
    for (var k = 0; k < 3; k = k + 1) {
        let M = mix(P, Q, OCCLUSION_TAPS[k]);
        let uv = screen_uv(v, M);
        if (uv.x < 0.0) {
            continue;
        }
        let behind = view_depth(v, M) - view_depth(v, world_px(t_depth, v, vec2<i32>(uv * dims)));
        if (behind > bias && behind < thickness) {
            return true;
        }
    }
    return false;
}

fn last_order(k: u32, t: vec2<i32>) -> vec3<f32> {
    switch k {
        case 1u: { return finite(textureLoad(t_order_1, t, 0).rgb); }
        case 2u: { return finite(textureLoad(t_order_2, t, 0).rgb); }
        case 3u: { return finite(textureLoad(t_order_3, t, 0).rgb); }
        default: { return finite(textureLoad(t_order_4, t, 0).rgb); }
    }
}

const MAX_BOUNCES: u32 = 5u;

fn way_off(P: vec3<f32>, at: vec2<i32>) -> f32 {
    return abs(distance(P, p.prev_camera_pos.xyz) - textureLoad(t_prev, at, 0).a);
}

fn turned_from(N: vec3<f32>, at: vec2<i32>) -> bool {
    return dot(N, textureLoad(t_prev_normal, at, 0).xyz * 2.0 - 1.0) < REJECT_TURN;
}

// None on a lightmap, by last frame's source, nor where that saw another surface: the opaque
// pass drops it (`fitting`).
fn cache_share(px: vec2<i32>, P: vec3<f32>, N: vec3<f32>) -> f32 {
    if (p.beside.x == 0.0) {
        return 0.0;
    }
    let was = prev_uv(P);
    if (was.x < 0.0) {
        return 0.0;
    }
    let at = vec2<i32>(was * vec2<f32>(textureDimensions(t_in)));
    if (dot(N, N) > 0.0) {
        let dist = distance(P, p.camera_pos.xyz);
        let off = way_off(P, at);
        let off_plane = off * abs(dot(normalize(P - p.prev_camera_pos.xyz), N));
        if (off > REJECT * dist || off_plane > REJECT_PLANE * dist || turned_from(N, at)) {
            return 0.0;
        }
    }
    return saturate(textureLoad(t_cached, px, 0).a) * textureLoad(t_in, at, 0).a;
}

struct Gathered {
    sums: array<vec3<f32>, 5>,
    whole: f32,
};

fn gather(frag: vec4<f32>, bounces: u32) -> Gathered {
    var sums = array<vec3<f32>, 5>();
    let step = i32(p.params.w);
    let px = vec2<i32>(frag.xy) * step;
    let d = load_depth(t_depth, px);
    if (p.camera_fwd.w < 0.5 || depth::is_sky(d)) {
        return Gathered(sums, 1.0);
    }
    let v = view();
    let P = world_at(t_depth, v, px, d);
    let N = normal_at(t_depth, v, px, P, step);
    let cached = cache_share(px, P, N);
    if (dot(N, N) == 0.0) {
        return Gathered(sums, 1.0 - cached);
    }
    let tb = tangents(N);
    let radius = reach_at(P, cached);
    let n = samples();
    // IGN's temporal offset (Jimenez 2014): a still pattern left blotches.
    let turn = vec2<f32>(5.588238 * p.camera_pos.w);
    let rot = ign(frag.xy + turn) * 6.2831853;
    let jitter = ign(frag.yx + 17.0 + turn);
    let dims = vec2<f32>(textureDimensions(t_depth));
    let source = vec2<f32>(textureDimensions(t_in));
    let bias = slope_bias(v, P, N, radius, dims);
    // One pixel's depth step at the reach, not `slope_bias`: the taps sit in the open.
    let between = 0.02 * radius + radius / max(radius_in_pixels(v, P, radius, dims), 1e-3);
    for (var i = 0u; i < n; i = i + 1u) {
        let s = fract(f32(i) * 0.7548777 + jitter);
        let S = P + N * (0.02 * radius) + hemisphere(i, n, rot, N, tb) * (radius * mix(0.1, 1.0, s));
        let uv = screen_uv(v, S);
        if (uv.x < 0.0) {
            continue;
        }
        let q = vec2<i32>(uv * dims);
        let dq = load_depth(t_depth, q);
        if (depth::is_sky(dq)) {
            continue;
        }
        let Q = world_at(t_depth, v, q, dq);
        let to_q = Q - P;
        let dist = length(to_q);
        let NQ = normal_at(t_depth, v, q, Q, 1);
        let facing = dot(N, to_q) > bias && dot(NQ, -to_q) > 0.0;
        // Fades out over the last third of 1.5 radii.
        let reach = saturate(3.0 - 2.0 * dist / radius);
        let was = prev_uv(Q);
        if (!facing || reach <= 0.0 || was.x < 0.0 || blocked(v, P, Q, dims, between, radius)) {
            continue;
        }
        let at = vec2<i32>(was * source);
        let light = finite(textureLoad(t_in, at, 0).rgb);
        sums[0] += light * reach;
        if (bounces > 1u && cached < 1.0) {
            let passed = textureLoad(t_response, at, 0).rgb * (reach * (1.0 - cached));
            for (var k = 1u; k < bounces; k = k + 1u) {
                sums[k] += passed * last_order(k, at);
            }
        }
    }
    return Gathered(sums, 1.0 - cached);
}

fn samples() -> u32 {
    return u32(p.params.z);
}

@fragment
fn fs_gather(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let found = gather(frag, 1u);
    return vec4<f32>(finite(found.sums[0] * (p.params.y / f32(max(samples(), 1u)))), found.whole);
}

struct Orders {
    @location(0) sum: vec4<f32>,
    @location(1) first: vec4<f32>,
    @location(2) second: vec4<f32>,
    @location(3) third: vec4<f32>,
    @location(4) fourth: vec4<f32>,
};

@fragment
fn fs_gather_orders(@builtin(position) frag: vec4<f32>) -> Orders {
    let bounces = min(u32(p.prev_camera_pos.w), MAX_BOUNCES);
    let found = gather(frag, bounces);
    var orders = found.sums;
    var sum = vec3<f32>(0.0);
    for (var k = 0u; k < bounces; k = k + 1u) {
        orders[k] = finite(orders[k] / f32(max(samples(), 1u)));
        sum += orders[k];
    }
    return Orders(
        vec4<f32>(finite(sum * p.params.y), found.whole),
        vec4<f32>(orders[0], 1.0),
        vec4<f32>(orders[1], 1.0),
        vec4<f32>(orders[2], 1.0),
        vec4<f32>(orders[3], 1.0),
    );
}

@fragment
fn fs_blur(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
    let step = i32(p.params.w);
    let base = vec2<i32>(frag.xy);
    let d = load_depth(t_depth, base * step);
    if (depth::is_sky(d)) {
        return vec4<f32>(0.0);
    }
    let v = view();
    let center = view_depth(v, world_at(t_depth, v, base * step, d));
    return vec4<f32>(bilateral_blur(t_depth, v, t_in, base, step, 3, center).rgb, 1.0);
}

struct Accumulated {
    @location(0) result: vec4<f32>,
    @location(1) normal: vec4<f32>,
};

@fragment
fn fs_accumulate(@builtin(position) frag: vec4<f32>) -> Accumulated {
    let step = i32(p.params.w);
    let t = vec2<i32>(frag.xy);
    let d = load_depth(t_depth, t * step);
    if (depth::is_sky(d)) {
        return Accumulated(vec4<f32>(0.0), vec4<f32>(0.5, 0.5, 0.5, 1.0));
    }
    let v = view();
    let P = world_at(t_depth, v, t * step, d);
    let N = normal_at(t_depth, v, t * step, P, step);
    let now = textureLoad(t_in, t, 0);
    let normal = vec4<f32>(N * 0.5 + 0.5, now.a);
    let dist = distance(P, p.camera_pos.xyz);
    let last = vec2<i32>(textureDimensions(t_in)) - 1;
    let light = finite(now.rgb);
    let was = prev_uv(P);
    if (p.camera_fwd.w < 0.5 || was.x < 0.0) {
        return Accumulated(vec4<f32>(light, dist), normal);
    }
    let at = vec2<i32>(was * vec2<f32>(last + 1));
    let history = textureLoad(t_prev, at, 0);
    if (way_off(P, at) > REJECT * dist || turned_from(N, at)) {
        return Accumulated(vec4<f32>(light, dist), normal);
    }
    // A light switched off, or a surface uncovered behind a mover, never lingers.
    var lo = light;
    var hi = light;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let c = finite(textureLoad(t_in, clamp(t + vec2<i32>(x, y), vec2<i32>(0), last), 0).rgb);
            lo = min(lo, c);
            hi = max(hi, c);
        }
    }
    let kept = clamp(finite(history.rgb), lo, hi);
    return Accumulated(vec4<f32>(mix(light, kept, HISTORY), dist), normal);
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
    return vec4<f32>(bilateral_upsample(t_depth, v, t_in, px, step, center).rgb, 1.0);
}
