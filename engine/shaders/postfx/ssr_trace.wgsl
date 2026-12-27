// SSR's march, which writes each pixel's hit and its spread for `postfx/ssr.wgsl` to resolve.
// At a divisor of 1 `fs_trace` marches every pixel. Above it `fs_blocks` marches one pixel a
// block into targets that much smaller, `fs_gather` shares those among each block's pixels, and
// `fs_mirrors` marches the near-mirrors, whose detail a shared hit would blur, at full size.

#import fullscreen
#import lighting::ssr_surface
#import lighting::ssr_march
#import numeric
#import postfx::ssr_view::{params, t_color, s_color, t_velocity, t_weight, t_applied, view_forward, world_at, world_px, NEAR_MIRROR, cone, geometric_normal, across, UNIT_CONE, UNIT_MAX, COUNT_SCALE, FOUND_FLOOR, takes}

@vertex
fn vs_fullscreen(@builtin(vertex_index) vid: u32) -> @builtin(position) vec4<f32> {
    return fullscreen::triangle(vid);
}

struct Traced {
    @location(0) hit: vec4<f32>,
    @location(1) spread: vec4<f32>,
};

const MISSED: Traced = Traced(vec4<f32>(0.0), vec4<f32>(1.0, 0.0, 0.0, 0.0));

struct Pixel {
    surface: ssr_surface::SsrSurface,
    depth: f32,
    traces: bool,
};

fn pixel(px: vec2<i32>) -> Pixel {
    let s = ssr_surface::decode(textureLoad(t_weight, px, 0), textureLoad(t_applied, px, 0));
    let depth = textureLoad(t_velocity, px, 0).z;
    let fade = ssr_surface::smoothness_fade(s.roughness, params.surface.x, params.surface.y);
    return Pixel(s, depth, takes(s, fade, depth));
}

fn march(px: vec2<i32>, here: Pixel) -> Traced {
    let s = here.surface;
    let dim = vec2<f32>(textureDimensions(t_color));
    let uv = (vec2<f32>(px) + 0.5) / dim;
    let fwd = view_forward();
    let world = world_at(uv, here.depth, fwd);
    let r = reflect(normalize(world - params.camera_pos.xyz), s.normal);
    // A normal map can aim the ray into its own surface: a miss, or the floor reflects itself.
    if (dot(r, geometric_normal(px, world, fwd, s.normal)) < 0.0) {
        return MISSED;
    }
    let origin = world + s.normal * 0.02;
    let f = ssr_march::Frame(params.view_proj, params.camera_pos.xyz, fwd, vec4<f32>(0.0, 0.0, 1.0, 0.0));
    let c = cone(s.roughness);
    // Sharp (`blur_scale` 0): the resolve blurs hits by the cone.
    let hit = ssr_march::trace_hit(f, t_velocity, t_color, s_color, origin, r, i32(params.march.x), params.march.y, c, 0.0);
    if (hit.dist <= 0.0) {
        return MISSED;
    }
    // An emissive past f16 is `inf` in the copy: no reflection.
    let w = select(0.0, hit.colour.w, numeric::finite4(hit.colour));
    let unit = min(across(world, hit.dist, UNIT_CONE, dim) / UNIT_CONE, UNIT_MAX);
    let k = max(w, FOUND_FLOOR);
    let found = vec4<f32>(1.0, unit * k, k * COUNT_SCALE, 0.0);
    if (w <= 0.0) {
        return Traced(vec4<f32>(0.0), found);
    }
    return Traced(vec4<f32>(hit.colour.rgb * w, w), found);
}

@fragment
fn fs_trace(@builtin(position) pos: vec4<f32>) -> Traced {
    let px = vec2<i32>(pos.xy);
    let here = pixel(px);
    if (!here.traces) {
        discard;
    }
    return march(px, here);
}

fn near_mirror(p: Pixel) -> bool {
    return p.surface.roughness <= NEAR_MIRROR;
}

fn divisor() -> i32 {
    return i32(params.march.z);
}

// The pixel of its block this frame marches (`SsrParams::marched_pixel`).
fn offset() -> vec2<i32> {
    let i = i32(params.march.w);
    return vec2<i32>(i % divisor(), i / divisor());
}

fn source_of(q: vec2<i32>) -> vec2<i32> {
    let top = vec2<i32>(textureDimensions(t_velocity)) - 1;
    return min(q * divisor() + offset(), top);
}

@fragment
fn fs_blocks(@builtin(position) pos: vec4<f32>) -> Traced {
    let px = source_of(vec2<i32>(pos.xy));
    let here = pixel(px);
    if (!here.traces || near_mirror(here)) {
        discard;
    }
    return march(px, here);
}

@fragment
fn fs_mirrors(@builtin(position) pos: vec4<f32>) -> Traced {
    let px = vec2<i32>(pos.xy);
    let here = pixel(px);
    if (!here.traces || !near_mirror(here)) {
        discard;
    }
    return march(px, here);
}

@group(1) @binding(0) var t_block_hits: texture_2d<f32>;
@group(1) @binding(1) var t_block_spread: texture_2d<f32>;

const SAME_NORMAL: f32 = 0.9;

// Its four nearest marched pixels, bilinear from where they were marched, on its own surface
// only: within a depth slack of its plane, not of its depth, which a grazing floor's
// neighbours leave.
@fragment
fn fs_gather(@builtin(position) pos: vec4<f32>) -> Traced {
    let px = vec2<i32>(pos.xy);
    let here = pixel(px);
    if (!here.traces || near_mirror(here)) {
        discard;
    }
    let fwd = view_forward();
    let world = world_px(px, fwd);
    let n = here.surface.normal;
    let at = vec2<f32>(px - offset()) / f32(divisor());
    let base = vec2<i32>(floor(at));
    let f = at - floor(at);
    let last = vec2<i32>(textureDimensions(t_block_hits)) - 1;
    var hit = vec4<f32>(0.0);
    var spread = vec4<f32>(0.0);
    var weight = 0.0;
    for (var i = 0; i < 4; i = i + 1) {
        let o = vec2<i32>(i & 1, i >> 1u);
        let w = select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1);
        let q = clamp(base + o, vec2<i32>(0), last);
        let there = textureLoad(t_block_spread, q, 0);
        // x 0: its pixel takes no SSR, or is a mirror `fs_mirrors` marches.
        if (w <= 0.0 || there.x <= 0.0) {
            continue;
        }
        let src = source_of(q);
        let off_plane = abs(dot(n, world_px(src, fwd) - world));
        if (off_plane > here.depth * ssr_march::DEPTH_SLACK || dot(pixel(src).surface.normal, n) < SAME_NORMAL) {
            continue;
        }
        hit = hit + textureLoad(t_block_hits, q, 0) * w;
        spread = spread + there * w;
        weight = weight + w;
    }
    if (weight <= 0.0) {
        return MISSED;
    }
    return Traced(hit / weight, spread / weight);
}
