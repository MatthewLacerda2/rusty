// A streamed piece's stand-in (`passes::stand_ins`): unlit base colour and emission from its
// atlas, lit by the directional lights and the scene's ambient, or the surface cache where the
// camera runs one, then fogged as a surface is. Drawn in the opaque scene pass, after the
// solids, into the same targets, and in the depth prepass too, for the surface cache alone.

#import common::fog_factor
#import forward::bindings::{camera, lighting}
#import forward::facing::{facing_normal, seen_from_behind}
#import forward::lod_fade
#import forward::sun_shadow::{shadow_cascade, sun_shadow_parts}
#import forward::lighting::{ambient_occlusion, cached_light, flat_ambient, indirect_bounce, lamp, ssil_realtime, ssil_response, with_ssil_share}
#import forward::motion::{VelocitySsrTargets, VelocityTargets, motion_texel}
#import forward::transparent
#import forward::view_inputs::{NO_MAP_MIP, SOURCE_FLAT_AMBIENT, SOURCE_SURFACE_CACHE, ViewInputs}
#import forward::view_mode
#import forward::view_modes::dispatch

@group(1) @binding(0) var t_base: texture_2d<f32>;
@group(1) @binding(1) var t_emission: texture_2d<f32>;
@group(1) @binding(2) var s_atlas: sampler;

struct VertexIn {
    // Authored space: `shift` is the floating origin's, one for every stand-in.
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) shift: vec3<f32>,
};

struct VertexOut {
    // The scene pass meets the prepass's depth bit for bit (`shader.wgsl`).
    @invariant @builtin(position) clip_position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) clip_now: vec4<f32>,
    @location(4) clip_prev: vec4<f32>,
    @location(5) @interpolate(flat) fade: u32,
};

@vertex
fn vs_main(in: VertexIn, @builtin(instance_index) fade: u32) -> VertexOut {
    let world = in.position + in.shift;
    let clip = camera.view_proj * vec4<f32>(world, 1.0);
    // `prev_view_proj` is moved with the origin (`motion::history`), so a shift is no motion.
    let prev = camera.prev_view_proj * vec4<f32>(world, 1.0);
    return VertexOut(clip, world, in.normal, in.uv, clip, prev, fade);
}

// A dielectric's reflectance, at full roughness: the atlas keeps no finish.
const F0: f32 = 0.04;

fn shade(in: VertexOut) -> vec4<f32> {
    let color = lit_color(in);
    // Last, after every texture read (`lod_fade.wgsl`).
    lod_fade::clip(in.fade, in.clip_position.xy, camera.lod.y);
    return color;
}

struct Indirect {
    // E / pi.
    light: vec3<f32>,
    occlusion: f32,
    source: u32,
};

// As the piece's own surfaces take theirs (`forward::lightmap::indirect_diffuse`), so the swap
// keeps it. With the cache off no stand-in is in the depth SSAO and SSIL read: what they found
// at this pixel is of what lies behind.
fn indirect_at(pixel: vec2<f32>, N: vec3<f32>) -> Indirect {
    let ambient = flat_ambient(N);
    if (camera.ssil.y <= 0.5) {
        return Indirect(ambient, 1.0, SOURCE_FLAT_AMBIENT);
    }
    let cached = cached_light(pixel);
    let light = ambient * (1.0 - cached.a) + cached.rgb + indirect_bounce(pixel);
    let source = select(SOURCE_FLAT_AMBIENT, SOURCE_SURFACE_CACHE, cached.a > 0.5);
    return Indirect(light, ambient_occlusion(pixel), source);
}

fn lit_color(in: VertexOut) -> vec4<f32> {
    let base = textureSampleBias(t_base, s_atlas, in.uv, camera.lod.x).rgb;
    let emission = textureSampleBias(t_emission, s_atlas, in.uv, camera.lod.x).rgb;
    let N = facing_normal(in.normal, seen_from_behind(in.normal, in.world, true));
    let V = normalize(camera.camera_pos - in.world);
    let albedo = select(base, vec3<f32>(1.0), view_mode::lights_white());

    let around = indirect_at(in.clip_position.xy, N);
    let taken = albedo * (1.0 - F0) * around.occlusion;
    let indirect = around.light * taken;
    let shadow = sun_shadow_parts(in.world, N);
    var direct = vec3<f32>(0.0);
    // The atlas is unlit, so a sun baked into the piece's lightmap lights this too, unshadowed:
    // its shadows are in that lightmap alone.
    for (var i = 0u; i < lighting.num_dir_lights + lighting.num_baked_dir_lights; i = i + 1u) {
        let sun = lighting.dir_lights[i];
        let shadowed = select(1.0, mix(shadow.x, 1.0, shadow.y), i == 0u && lighting.num_dir_lights > 0u);
        let radiance = sun.color * sun.intensity * shadowed;
        direct += lamp(N, V, normalize(-sun.direction), radiance, vec3<f32>(0.0), vec3<f32>(F0), 1.0, 0.0, 1.0, albedo, vec4<f32>(0.0), sun.bounce_baked);
    }
    if (view_mode::debug_view()) {
        let facing = saturate(abs(dot(N, V)));
        let v = ViewInputs(albedo, N, 0.0, 1.0, emission, around.occlusion, direct, indirect, around.source, facing, 0.0, shadow_cascade(in.world), NO_MAP_MIP, -1, vec4<f32>(0.0));
        return vec4<f32>(dispatch::output(camera.view.x, v), 1.0);
    }
    ssil_realtime += emission;
    let clear = 1.0 - transparent::surface_fog(in.world);
    ssil_realtime *= clear;
    ssil_response = taken * clear;
    let fog = fog_factor(camera.fog, in.world, camera.camera_pos);
    let air = transparent::volumetric(in.world);
    let lit = mix(direct + indirect + emission, camera.fog.color, fog) * air.a + air.rgb;
    return transparent::finite_hdr(vec4<f32>(lit, 1.0));
}

// The pixels the colour entries keep, and no other.
@fragment
fn fs_depth(in: VertexOut) {
    lod_fade::clip(in.fade, in.clip_position.xy, camera.lod.y);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    return shade(in);
}

@fragment
fn fs_main_ssil(in: VertexOut) -> @location(0) vec4<f32> {
    return shade_for_ssil(in);
}

fn shade_for_ssil(in: VertexOut) -> vec4<f32> {
    return with_ssil_share(shade(in), in.clip_position.xy);
}

fn moved(in: VertexOut) -> vec4<f32> {
    return motion_texel(in.clip_now, in.clip_prev, in.world);
}

@fragment
fn fs_velocity(in: VertexOut) -> VelocityTargets {
    return VelocityTargets(shade(in), moved(in));
}

@fragment
fn fs_velocity_ssil(in: VertexOut) -> VelocityTargets {
    return VelocityTargets(shade_for_ssil(in), moved(in));
}

// Zeroes, so a glossy solid hidden behind the stand-in reflects nothing onto it.
@fragment
fn fs_velocity_ssr(in: VertexOut) -> VelocitySsrTargets {
    return VelocitySsrTargets(shade(in), moved(in), vec4<f32>(0.0), vec4<f32>(0.0));
}

@fragment
fn fs_velocity_ssr_ssil(in: VertexOut) -> VelocitySsrTargets {
    return VelocitySsrTargets(shade_for_ssil(in), moved(in), vec4<f32>(0.0), vec4<f32>(0.0));
}
