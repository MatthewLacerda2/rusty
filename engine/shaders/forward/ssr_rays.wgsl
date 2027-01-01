// The translucents' traced rays: SSR's *Mixed* (`postfx/ssr_transparent.wgsl`) and refraction's
// (`postfx/refraction_rays.wgsl`). `t_ssr_rays` holds three layers of each: the nearest one's
// surface, its ray, and the ray its neighbours bound (`postfx/ssr_transparent_bound.wgsl`).

#define_import_path forward::ssr_rays

#import forward::bindings::{camera, draw, t_opaque, t_ssr_rays}
#import lighting::record_texel
#import lighting::ssr_surface

// A texel counts on the surface it was traced from only: depth share, normal cosine, as
// `postfx/ssr_rays.wgsl`'s `shared_ray` tests an opaque pixel's.
const SAME_DEPTH: f32 = 0.05;
const SAME_NORMAL: f32 = 0.9;
// A surface texel's roughness when its ray leaves below the surface (`surface_texel`).
const NO_RAY: f32 = -1.0;
const BOUNDED: i32 = 2;

// Depth along the view axis, as the velocity target holds it.
fn view_depth(world: vec3<f32>) -> f32 {
    return dot(camera.clusters.view_z.xyz, world) + camera.clusters.view_z.w;
}

// `camera.view.y`, 0 unless a refracted ray is traced: each kind's divisor (0: none) and, in its
// prepass, `BENDS`. Both share the larger size, each in its corner, refraction's layers last.
const BENT_DIVISOR: u32 = 15u;
const SSR_SHIFT: u32 = 4u;
const BENDS: u32 = 256u;

struct Traced {
    // rgb radiance, a its share.
    light: vec4<f32>,
    // A ray was traced, though it may hit nothing.
    known: bool,
};

// 0 on the one-layer stand-in and on the surface cache's two, which an opaque pass binds.
fn traced_ray(world: vec3<f32>, N: vec3<f32>, pixel: vec2<f32>) -> vec4<f32> {
    let divisor = camera.view.y >> SSR_SHIFT;
    if (textureNumLayers(t_ssr_rays) <= u32(BOUNDED) || (camera.view.y != 0u && divisor == 0u)) {
        return vec4<f32>(0.0);
    }
    var size = textureDimensions(t_ssr_rays);
    if (divisor != 0u) {
        size = over(divisor);
    }
    return ray_from(world, N, pixel, size, 0).light;
}

fn refracted_ray(world: vec3<f32>, N: vec3<f32>, pixel: vec2<f32>) -> Traced {
    let divisor = camera.view.y & BENT_DIVISOR;
    if (divisor == 0u) {
        return Traced(vec4<f32>(0.0), false);
    }
    let first = select(0, BOUNDED + 1, (camera.view.y >> SSR_SHIFT) != 0u);
    return ray_from(world, N, pixel, over(divisor), first);
}

fn over(divisor: u32) -> vec2<u32> {
    return (textureDimensions(t_opaque) + divisor - 1u) / divisor;
}

fn ray_from(world: vec3<f32>, N: vec3<f32>, pixel: vec2<f32>, size: vec2<u32>, first: i32) -> Traced {
    let rays = vec2<i32>(size);
    let at = pixel / vec2<f32>(textureDimensions(t_opaque)) * vec2<f32>(rays) - 0.5;
    let base = vec2<i32>(floor(at));
    let f = at - floor(at);
    let depth = view_depth(world);
    var sum = vec3<f32>(0.0);
    var hits = 0.0;
    var share = 0.0;
    var weight = 0.0;
    for (var i = 0; i < 4; i = i + 1) {
        let o = vec2<i32>(i & 1, i >> 1);
        let q = clamp(base + o, vec2<i32>(0), rays - 1);
        let w = select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1);
        let s = textureLoad(t_ssr_rays, q, first, 0);
        let near_depth = s.w > 0.0 && abs(s.w - depth) <= SAME_DEPTH * depth;
        if (!near_depth || w <= 0.0 || dot(ssr_surface::oct_decode(s.xy), N) < SAME_NORMAL) {
            continue;
        }
        let ray = textureLoad(t_ssr_rays, q, first + BOUNDED, 0);
        weight += w;
        if (ray.a > 0.0) {
            sum += ray.rgb * w;
            share += ray.a * w;
            hits += w;
        }
    }
    if (hits <= 0.0) {
        return Traced(vec4<f32>(0.0), weight > 0.0);
    }
    return Traced(vec4<f32>(sum / hits, share / weight), true);
}

fn hidden(world: vec3<f32>) -> bool {
    let clip = camera.view_proj * vec4<f32>(world, 1.0);
    let uv = vec2<f32>(clip.x / clip.w * 0.5 + 0.5, 0.5 - clip.y / clip.w * 0.5);
    let size = textureDimensions(t_opaque);
    let px = min(vec2<u32>(clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)) * vec2<f32>(size)), size - 1u);
    return textureLoad(t_opaque, px, 0).a < distance(camera.camera_pos, world);
}

// `fs_ssr_transparent`'s: octahedral normal, roughness (a refracted ray's: its material's record),
// view depth; none where hidden. A reflection the shaded normal turns below the geometric surface
// `G`, as a rippled pool's, traces nothing (`NO_RAY`), or it would show the floor under it.
fn surface_texel(world: vec3<f32>, N: vec3<f32>, G: vec3<f32>, roughness: f32) -> vec4<f32> {
    if ((camera.view.y & BENDS) != 0u) {
        if (draw.material >= record_texel::MOST || hidden(world)) {
            discard;
        }
        return vec4<f32>(ssr_surface::oct_encode(N), record_texel::pack(draw.material), view_depth(world));
    }
    let fade = ssr_surface::smoothness_fade(roughness, camera.ssr.z, camera.ssr.w);
    if (fade <= 0.0 || hidden(world)) {
        discard;
    }
    let V = normalize(camera.camera_pos - world);
    let below = dot(reflect(-V, N), faceForward(G, -V, G)) < 0.0;
    return vec4<f32>(ssr_surface::oct_encode(N), select(roughness, NO_RAY, below), view_depth(world));
}
