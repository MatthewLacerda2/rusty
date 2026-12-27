// Directional specular, as Bakery's and Frostbite's (Unity has none): it lights the page's
// dominant direction as one GGX light. Only the lamps' share (A) feeds it; the environment
// reflection holds bounce, sky and emission.

#define_import_path forward::lightmap

#import common::PI
#import forward::bindings::{lighting, material, objects, proxy_volume_of, s_linear_clamp, t_lightmap_dirs, t_lightmaps, RENDER_FACE_BOTH}
#import forward::lighting::{cached_light, cached_rebalance, decode_lightmap_direction, diffuse_response, flat_ambient, lightmap_direction_rebalance, probe_irradiance, specular_response}
#import forward::view_inputs::{SOURCE_FLAT_AMBIENT, SOURCE_LIGHTMAP, SOURCE_PROBE, SOURCE_PROXY_VOLUME, SOURCE_SURFACE_CACHE}

// A lightmapped surface's baked light: `irradiance` its E / pi, the Lambert response `* albedo`
// gives as a realtime light's does, and `specular` the directional page's lobe (zero without
// one), which the caller weighs by its specular occlusion.
struct LightmapLight {
    irradiance: vec3<f32>,
    specular: vec3<f32>,
};

struct IndirectDiffuse {
    light: LightmapLight,
    baked: vec3<f32>,
    source: u32,
};

fn indirect_diffuse(pixel: vec2<f32>, at: vec3<f32>, uv: vec2<f32>, instance: vec3<u32>, lod: f32, behind: bool, translucent: bool, N: vec3<f32>, Ng: vec3<f32>, V: vec3<f32>, F0: vec3<f32>, F90: f32, roughness: f32) -> IndirectDiffuse {
    let object = objects[instance.x];
    if (object.lightmap_page > 0u) {
        let light = lightmap_light(uv, object.lightmap_page - 1u, lod, object.lightmap_directional == 1u, behind, N, Ng, V, F0, F90, roughness);
        return IndirectDiffuse(light, light.irradiance, SOURCE_LIGHTMAP);
    }
    var baked: vec3<f32>;
    var source = SOURCE_FLAT_AMBIENT;
    if (object.use_sh == 1u) {
        baked = probe_irradiance(at, N, instance) / PI;
        source = select(SOURCE_PROBE, SOURCE_PROXY_VOLUME, proxy_volume_of(instance.z) != 0u);
    } else {
        baked = flat_ambient(N);
    }
    let cached = cached_light(pixel);
    if (cached.a > 0.5) {
        source = SOURCE_SURFACE_CACHE;
    }
    let light = LightmapLight(baked * (1.0 - cached.a) + cached.rgb * cached_rebalance(pixel, N, Ng, V, translucent), vec3<f32>(0.0));
    return IndirectDiffuse(light, baked, source);
}

fn lightmap_light(uv: vec2<f32>, layer: u32, lod: f32, directional: bool, behind: bool, N: vec3<f32>, Ng: vec3<f32>, V: vec3<f32>, F0: vec3<f32>, F90: f32, roughness: f32) -> LightmapLight {
    var out = LightmapLight(textureSampleLevel(t_lightmaps, s_linear_clamp, uv, layer, lod).rgb, vec3<f32>(0.0));
    if (directional) {
        var dir = decode_lightmap_direction(textureSampleLevel(t_lightmap_dirs, s_linear_clamp, uv, layer, lod));
        // The bake traced the drawn side, of `Both` the front: its back mirrors it, unlobed.
        if (behind && material().render_face == RENDER_FACE_BOTH) {
            dir = vec4<f32>(reflect(dir.xyz, Ng), 0.0);
        }
        out.specular = baked_specular(out.irradiance, dir, N, Ng, V, F0, F90, roughness);
        out.irradiance *= lightmap_direction_rebalance(dir.xyz, N, Ng);
    }
    return out;
}

// The least diffuse response the radiance is divided by, so a normal map turned toward a light
// grazing Ng never makes a highlight of a whisker of light. Lambert's reaches it about 84° off
// Ng (closer to the plane, a flat surface's highlight weakens by Ng·L / 0.1); the squared
// wrap's at about 112° (Ng·L ≈ -0.37), past the surface's horizon, so under `HalfLambert` it
// holds only for a light behind the surface a normal map has turned toward.
const GRAZING_FLOOR: f32 = 0.1;

// The bake's `LAMP_RAMP` (`lightmap::share_tests`): below it the page's direction is partly
// all light's mean, not the lamps', so the lobe fades with it.
const LAMP_RAMP: f32 = 0.25;

// Below this directionality the page's 8-bit vector is too short to aim a highlight.
const MIN_DIRECTIONALITY: f32 = 0.02;

fn baked_specular(texel: vec3<f32>, dir: vec4<f32>, N: vec3<f32>, Ng: vec3<f32>, V: vec3<f32>, F0: vec3<f32>, F90: f32, roughness: f32) -> vec3<f32> {
    let aimed = saturate(dir.w / LAMP_RAMP);
    let share = dir.w * aimed * lighting.baked_specular;
    let directionality = length(dir.xyz);
    if (share <= 0.0 || directionality < MIN_DIRECTIONALITY) {
        return vec3<f32>(0.0);
    }
    let L = dir.xyz / directionality;
    let radiance = texel * PI * share / max(diffuse_response(dot(Ng, L)), GRAZING_FLOOR);
    return specular_response(N, V, L, radiance, F0, F90, roughness);
}
