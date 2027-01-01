// *Ray-traced refraction*: `fs_ray` traces the ray that enters the nearest such glass
// (`shader.wgsl`'s `fs_ssr_transparent`, at the rays' size) and shades its hit as SSR's are.
// `ssr_transparent_bound.wgsl` bounds it by its neighbours, and the forward pass blends that in
// where its own march missed (`forward::refraction`).

#import fullscreen
#import common::fog_factor
#import depth
#import fog::volumetric::{through_volume, volumetric_fog}
#import forward::bindings::{camera, s_linear_clamp, t_fog_volume}
#import lighting::bend
#import lighting::record_texel
#import lighting::ssr_surface
#import rt::trace::{trace_closest, hit_found}
#import rt::shade::rays_materials
#ifdef CACHE_LIT
#import surface_cache::reflect::shade
#else
#import rt::shade::shade
#endif

// Octahedral normal, material record, view depth (0: no surface).
@group(1) @binding(0) var t_surface: texture_2d<f32>;

// As SSR's.
const REACH_FADE: f32 = 0.2;

struct Corner {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) vid: u32) -> Corner {
    let clip = fullscreen::triangle(vid);
    return Corner(clip, vec2<f32>(clip.x * 0.5 + 0.5, 0.5 - clip.y * 0.5));
}

fn unproject(uv: vec2<f32>, d: f32) -> vec3<f32> {
    let world = camera.inv_view_proj * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0);
    return world.xyz / world.w;
}

fn view_depth(p: vec3<f32>) -> f32 {
    return dot(camera.clusters.view_z.xyz, p) + camera.clusters.view_z.w;
}

// View depth is affine along a pixel's ray.
fn world_at(uv: vec2<f32>, at: f32) -> vec3<f32> {
    let a = unproject(uv, depth::NEAR);
    let b = unproject(uv, (depth::NEAR + depth::FAR) * 0.5);
    return mix(a, b, (at - view_depth(a)) / (view_depth(b) - view_depth(a)));
}

// `t_surface` is as large as the larger kind of ray asks (`camera.view.y`, `forward::ssr_rays`).
fn full_height() -> f32 {
    let bent = camera.view.y & 15u;
    let reflected = (camera.view.y >> 4u) & 15u;
    let divisor = select(min(bent, reflected), bent, reflected == 0u);
    return f32(textureDimensions(t_surface).y * divisor);
}

// Under the air before the hit, and at least that before the glass.
fn aired(colour: vec3<f32>, world: vec3<f32>, at: vec3<f32>) -> vec3<f32> {
    let eye = camera.camera_pos;
    let fog = max(fog_factor(camera.fog, world, eye), fog_factor(camera.fog, at, eye));
    let far = select(at, world, view_depth(at) < view_depth(world));
    let air = volumetric_fog(t_fog_volume, s_linear_clamp, camera.volumetric, camera.view_proj, camera.clusters.view_z, far);
    return through_volume(mix(colour, camera.fog.color, fog), air);
}

// rgb radiance, a its weight: the reach's last fifth fades into what is beyond.
@fragment
fn fs_ray(in: Corner) -> @location(0) vec4<f32> {
    let s = textureLoad(t_surface, vec2<i32>(in.clip.xy), 0);
    if (s.w <= 0.0) {
        return vec4<f32>(0.0);
    }
    let m = rays_materials[record_texel::unpack(s.z)];
    let world = world_at(in.uv, s.w);
    let V = normalize(camera.camera_pos - world);
    let out = bend::through(m.refraction_model, m.ior, m.thickness, world, V, ssr_surface::oct_decode(s.xy));
    let reach = camera.lod.z;
    // Through the glass, where a thing nearer than its thickness stands, then on from its far side.
    var origin = world;
    var dir = out.inward;
    var hit = trace_closest(origin, dir, out.inside);
    let left = !hit_found(hit);
    if (left) {
        origin = out.at;
        dir = out.dir;
        hit = trace_closest(origin, dir, reach);
        if (!hit_found(hit)) {
            return vec4<f32>(0.0);
        }
    }
    let inside = select(hit.t, out.inside, left);
    let past = select(0.0, hit.t, left);
    let pixel = 2.0 * (distance(world, camera.camera_pos) + inside + past) / full_height();
    // A sphere's rays cross at its focus and spread past it.
    let power = 4.0 * (m.ior - 1.0) / (m.ior * max(m.thickness, 1e-3));
    let spread = select(1.0, max(past * power, 1.0), (m.refraction_model & bend::MODEL) == bend::SPHERE);
    let lit = aired(shade(hit, origin, dir, pixel * spread), world, origin + dir * hit.t);
    let c = lit * bend::absorbed(m.refraction_model, m.absorption.rgb, inside, past);
    let w = clamp((reach - past) / (reach * REACH_FADE), 0.0, 1.0);
    // Past f16, `inf`: no answer.
    return select(vec4<f32>(0.0), vec4<f32>(c, w), all(c < vec3<f32>(65000.0)));
}
