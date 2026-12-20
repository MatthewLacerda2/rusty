#define_import_path forward::reflection

#import lighting::environment::{unpack_blend, probe_slot, blended_reflection, SkyFill}
#import forward::bindings::{lighting, s_linear_clamp, t_refl_cube, t_skybox}

// `lighting::environment`'s functions over the forward pass's group 0. A light-probe capture
// turns the reflection off: Unity's light-probe bake carries no specular.
fn environment_reflection(world_pos: vec3<f32>, raw_r: vec3<f32>, N: vec3<f32>, roughness: f32, blend: u32, baked: vec2<f32>) -> vec3<f32> {
    if (lighting.env_reflection < 0.5) {
        return vec3<f32>(0.0);
    }
    let k = unpack_blend(blend);
    let first = lighting.refl_probes[probe_slot(k.first)];
    let second = lighting.refl_probes[probe_slot(k.second)];
    let fill = SkyFill(lighting.sky_textured, lighting.ambient.color);
    return blended_reflection(k, first, second, lighting.refl_probes[0], t_refl_cube, t_skybox, fill, s_linear_clamp, world_pos, normalize(raw_r), N, roughness, baked);
}

// Lagarde & de Rousiers, *Moving Frostbite to PBR*, as HDRP's
// `GetSpecularOcclusionFromAmbientOcclusion`, which squares perceptual roughness first.
fn specular_occlusion(n_dot_v: f32, ao: f32, roughness: f32) -> f32 {
    let alpha = roughness * roughness;
    return saturate(pow(max(n_dot_v + ao, 1e-6), exp2(-16.0 * alpha - 1.0)) - 1.0 + ao);
}
