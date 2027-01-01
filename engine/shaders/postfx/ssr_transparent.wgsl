// SSR's *Mixed* tracing for the translucents: `fs_ray` traces from the nearest `receive_ssr`
// translucent surface (`shader.wgsl`'s `fs_ssr_transparent`, at the rays' size) and shades its
// hit as an opaque pixel's ray is shaded. `ssr_transparent_bound.wgsl` bounds it by its
// neighbours, and the forward pass blends that in where its own march missed
// (`forward::transparent::reflect_ssr`).

#import fullscreen
#import common::fog_factor
#import lighting::ssr_surface
#import rt::trace::{trace_closest, hit_found}
#import rt::shade::RAY_OFFSET
#ifdef CACHE_LIT
#import surface_cache::reflect::shade
#else
#import rt::shade::shade
#endif
#import postfx::ssr_view::{params, t_velocity, view_forward, world_at, pixel_width, REACH_FADE}

// Octahedral normal, roughness (below 0: no ray), view depth (0: no surface).
@group(1) @binding(0) var t_surface: texture_2d<f32>;

@vertex
fn vs_fullscreen(@builtin(vertex_index) vid: u32) -> @builtin(position) vec4<f32> {
    return fullscreen::triangle(vid);
}

fn ray_size() -> vec2<f32> {
    let divisor = u32(params.rays.z);
    return vec2<f32>((textureDimensions(t_velocity) + divisor - 1u) / divisor);
}

// rgb radiance, a its weight: the reach's last fifth fades, as an opaque ray's merge does.
@fragment
fn fs_ray(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let s = textureLoad(t_surface, vec2<i32>(pos.xy), 0);
    if (s.w <= 0.0 || s.z < 0.0 || 1.0 - s.z < params.rays.x) {
        return vec4<f32>(0.0);
    }
    // The surface's corner of the target, which bent rays may have asked larger.
    let uv = pos.xy / ray_size();
    let world = world_at(uv, s.w, view_forward());
    let eye = params.camera_pos.xyz;
    let n = ssr_surface::oct_decode(s.xy);
    let r = reflect(normalize(world - eye), n);
    // As the forward pass's march leaves it: off the side the ray leaves from.
    let origin = world + faceForward(n, -r, n) * RAY_OFFSET;
    let reach = params.rays.y;
    let hit = trace_closest(origin, r, reach);
    if (!hit_found(hit)) {
        return vec4<f32>(0.0);
    }
    // The scene fog over the line from the eye to the hit, as an opaque pixel's ray takes it.
    let fog = fog_factor(params.fog, origin + r * hit.t, eye);
    let c = mix(shade(hit, origin, r, pixel_width(distance(world, eye) + hit.t)), params.fog.color, fog);
    let w = clamp((reach - hit.t) / (reach * REACH_FADE), 0.0, 1.0);
    // Past f16, `inf`: no reflection, as the march's.
    return select(vec4<f32>(0.0), vec4<f32>(c, w), all(c < vec3<f32>(65000.0)));
}
