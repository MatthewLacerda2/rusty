// The environment's specular, binding-free: textures, sampler and probes are arguments, so
// the forward pass and SSR's ray hits share it over their own bindings.

#define_import_path lighting::environment

#import lighting::sh::sh_basis
#import lighting::reflection_probe::{ReflectionProbe, parallax_correct}

// Unity URP's analytic environment BRDF (`BRDF.hlsl` `EnvironmentBRDFSpecular`). Its
// `surfaceReduction` is the energy a rough lobe loses, so a rough metal reads blurry, not
// black. The angle is `|N.V|`: a normal map can lean away from the camera on a face turned
// toward it, which would take the grazing Fresnel. `fs_main` passes the authored roughness, not
// the widened one: `specular_aa`'s spread would take `grazing` from 0.96 to 0.51.
fn environment_brdf(F0: vec3<f32>, F90: f32, dielectric_reflectivity: f32, metallic: f32, roughness: f32, N: vec3<f32>, V: vec3<f32>) -> vec3<f32> {
    let reflectivity = dielectric_reflectivity + (1.0 - dielectric_reflectivity) * metallic;
    let grazing = saturate(1.0 - roughness + reflectivity) * F90;
    let alpha = roughness * roughness;
    let fresnel = pow(1.0 - saturate(abs(dot(N, V))), 4.0);
    return mix(F0, vec3<f32>(grazing), fresnel) / (alpha * alpha + 1.0);
}

// Unity's Blend Probes, as `render::ibl::reflection_probes::pack_blend` packs them.
struct ProbeBlend {
    first: u32,
    second: u32,
    first_weight: f32,
    second_weight: f32,
};

fn unpack_blend(blend: u32) -> ProbeBlend {
    let first_weight = f32((blend >> 12u) & 1023u) / 1023.0;
    let second_weight = f32((blend >> 22u) & 1023u) / 1023.0;
    return ProbeBlend(blend & 63u, (blend >> 6u) & 63u, first_weight, second_weight);
}

// Slot 0 where `index` names none: never read.
fn probe_slot(index: u32) -> u32 {
    return max(index, 1u) - 1u;
}

// Else the procedural alpha takes the ambient colour.
struct SkyFill {
    textured: f32,
    ambient: vec3<f32>,
};

// `fallback` is slot 0. Every sample has an explicit level, so
// the per-instance branches are safe.
fn blended_reflection(k: ProbeBlend, first: ReflectionProbe, second: ReflectionProbe, fallback: ReflectionProbe, cubes: texture_cube_array<f32>, sky: texture_cube<f32>, fill: SkyFill, s: sampler, world_pos: vec3<f32>, R: vec3<f32>, N: vec3<f32>, roughness: f32, baked: vec2<f32>) -> vec3<f32> {
    let b = sh_basis(N);
    var out = vec3<f32>(0.0);
    if (k.first > 0u) {
        out += probe_reflection(first, cubes, s, world_pos, R, b, roughness, baked) * k.first_weight;
    }
    if (k.second > 0u) {
        out += probe_reflection(second, cubes, s, world_pos, R, b, roughness, baked) * k.second_weight;
    }
    let rest = select(1.0, max(1.0 - k.first_weight - k.second_weight, 0.0), k.first > 0u);
    if (rest > 0.002) {
        if (fallback.params.z > 0.5) {
            out += probe_reflection(fallback, cubes, s, world_pos, R, b, roughness, baked) * rest;
        } else {
            out += sky_reflection(sky, s, fill, R, roughness) * rest;
        }
    }
    return out;
}

fn probe_reflection(p: ReflectionProbe, cubes: texture_cube_array<f32>, s: sampler, world_pos: vec3<f32>, R: vec3<f32>, b: array<f32, 9>, roughness: f32, baked: vec2<f32>) -> vec3<f32> {
    let dir = select(R, parallax_correct(p, world_pos, R), p.params.y > 0.5);
    let lod = p.mip_base + roughness * (p.mip_count - 1.0);
    var cube = textureSampleLevel(cubes, s, dir, p.layer, lod).rgb;
    if (p.fade.y > 0.0) {
        cube = mix(cube, textureSampleLevel(cubes, s, dir, u32(p.fade.x), lod).rgb, p.fade.y);
    }
    return cube * p.params.x * probe_normalisation(p, b, baked);
}

// Probe normalisation (`docs/api/Reflection.md`): baked diffuse over the stored irradiance
// along N, both E / π luminance, held to [0, 1].
// `ibl::reflection_probes::uniform::normalisation` mirrors it on the CPU for the tests,
// constants included: change both together.
// `stored` never drops below `STORED_FLOOR` of the probe's mean, where an L2 SH of one bright
// lamp rings below zero; with `NORMALISE_BIAS` (E / π) on both sides, two zeros scale by 1.
const STORED_FLOOR: f32 = 0.25;
const NORMALISE_BIAS: f32 = 0.001;
fn probe_normalisation(p: ReflectionProbe, b: array<f32, 9>, baked: vec2<f32>) -> f32 {
    if (p.params.w < 0.5 || baked.y < 0.5) {
        return 1.0;
    }
    let stored = dot(p.irradiance[0], vec4<f32>(b[0], b[1], b[2], b[3]))
        + dot(p.irradiance[1], vec4<f32>(b[4], b[5], b[6], b[7]))
        + p.irradiance[2].x * b[8];
    let floor = p.irradiance[0].x * b[0] * STORED_FLOOR;
    return saturate((baked.x + NORMALISE_BIAS) / (max(stored, floor) + NORMALISE_BIAS));
}

fn baked_diffuse(ambient: vec3<f32>, baked: bool) -> vec2<f32> {
    return vec2<f32>(dot(ambient, vec3<f32>(0.2126, 0.7152, 0.0722)), select(0.0, 1.0, baked));
}

fn sky_reflection(sky: texture_cube<f32>, s: sampler, fill: SkyFill, R: vec3<f32>, roughness: f32) -> vec3<f32> {
    let lod = roughness * f32(textureNumLevels(sky) - 1u);
    let c = textureSampleLevel(sky, s, R, lod);
    if (fill.textured > 0.5) {
        return c.rgb;
    }
    return c.rgb + fill.ambient * c.a;
}
