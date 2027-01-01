use glam::{Mat4, Vec3};

use crate::gpu::lightmaps::Lightmaps;
use crate::gpu::uniforms::{
    pack_detail_shift, pack_in_bake, DetailUniform, MappingUniform, ObjectData, SurfaceUniform,
};
use crate::postfx::effects::ssr;
use crate::MaterialData;
use rusty_components::{MaterialAsset, RefractionModel, RenderFace, RenderMode};
use rusty_scene::lighting::lightmap_set::bakes_mesh;
use rusty_scene::rules::material::{uv_st, world_scale, BLEND_SHARPNESS_RANGE};
use rusty_scene::Scene;

pub(crate) fn material_data(lit: bool, material: Option<&MaterialAsset>) -> MaterialData {
    let is_lit = u32::from(lit);
    let color_tint = material_color_tint(material);

    let (metallic, roughness) = material.map_or((0.0, 0.5), |m| (m.metallic, m.roughness));

    let use_texture = u32::from(material.is_some_and(|m| m.base_color_map.is_some()));
    let use_metallic_map = u32::from(material.is_some_and(|m| m.metallic_map.is_some()));
    let use_roughness_map = u32::from(material.is_some_and(|m| m.roughness_map.is_some()));
    let use_normal_map = u32::from(material.is_some_and(|m| m.normal_map.is_some()));
    let use_emissive_map = u32::from(material.is_some_and(|m| m.emissive_map.is_some()));

    let use_cutout = u32::from(material.is_some_and(|m| m.render_mode == RenderMode::Cutout));
    let alpha_cutoff = material.map_or(0.5, |m| m.alpha_cutoff);

    let receive_decals =
        u32::from(lit && material.is_none_or(|m| m.receive_decals && !m.is_transparent()));

    let emissive = material.map_or([0.0; 4], |m| {
        [m.emissive[0], m.emissive[1], m.emissive[2], 0.0]
    });

    let reflects = |m: &MaterialAsset| (m.dielectric_f0(), m.dielectric_f90());
    let (f0, f90) = material.map_or_else(|| reflects(&MaterialAsset::default()), reflects);
    MaterialData {
        color_tint,
        use_texture,
        is_lit,
        metallic,
        roughness,
        use_metallic_map,
        use_roughness_map,
        use_normal_map,
        use_emissive_map,
        emissive,
        use_cutout,
        alpha_cutoff,
        receive_decals,
        render_face: material.map_or(RenderFace::Front, |m| m.render_face) as u32,
        surface: surface_uniform(lit, material),
        mapping: material.map_or_else(MappingUniform::default, mapping_uniform),
        normal_variance: [0; 4],
        dielectric_reflectance: [f0[0], f0[1], f0[2], f90],
        detail: material.map_or_else(DetailUniform::default, super::detail::detail_uniform),
        normal_scale: material.map_or(1.0, MaterialAsset::normal_amount),
        level_maps: super::map_slots::level_maps_uniform(material),
    }
}

pub(crate) fn mapping_uniform(c: &MaterialAsset) -> MappingUniform {
    let (low, high) = BLEND_SHARPNESS_RANGE.into_inner();
    MappingUniform {
        uv_st: uv_st(c),
        uv_mapping: c.uv_mapping as u32,
        world_scale: world_scale(c),
        blend_sharpness: c.blend_sharpness.clamp(low, high),
        _pad: 0,
    }
}

pub(crate) fn surface_uniform(lit: bool, material: Option<&MaterialAsset>) -> SurfaceUniform {
    let Some(m) = material else {
        return SurfaceUniform {
            receive_shadows: 1,
            receive_ssr: u32::from(lit),
            ..SurfaceUniform::default()
        };
    };
    let glass = m.is_transparent();
    let reads_opaque = lit && m.reads_opaque();
    let (refraction_model, thickness) = match m.refraction_model {
        RefractionModel::None => (0, 0.0),
        RefractionModel::Planar => (1, m.thickness),
        RefractionModel::Thin => (2, REFRACTION_THIN_DISTANCE),
        RefractionModel::Sphere => (REFRACTION_SPHERE, sphere_width(m.thickness)),
    };
    let traced = match m.traces_refraction() {
        true => REFRACTION_TRACED,
        false => 0,
    };
    SurfaceUniform {
        blend_mode: if glass { m.blend_mode as u32 } else { 0 },
        premultiply_diffuse: u32::from(lit && glass && m.preserves_specular()),
        receive_shadows: u32::from(m.receive_shadows),
        refraction_model: if reads_opaque {
            refraction_model | traced
        } else {
            0
        },
        ior: m.ior.max(1.0),
        thickness,
        uses_opaque: u32::from(reads_opaque),
        depth_postpass: u32::from(glass && m.depth_postpass),
        transmission: transmission(m.transmission_color, m.transmission),
        absorption: absorption(m.transmittance_color, m.absorption_distance, m.thickness),
        receive_ssr: u32::from(
            lit && if glass {
                ssr::transparent::traces(m)
            } else {
                m.receives_ssr()
            },
        ),
        reactive: if glass { m.reactive.gpu() } else { 0.0 },
        writes_motion: u32::from(glass && m.writes_motion),
        vertex_colors: u32::from(m.vertex_colors),
    }
}

fn transmission([r, g, b]: [f32; 3], amount: f32) -> [f32; 4] {
    [r * amount, g * amount, b * amount, amount]
}

/// A hand-written scene skips the setter's clamp; a NaN is no width.
fn sphere_width(thickness: f32) -> f32 {
    match thickness.is_nan() {
        true => 0.0,
        false => thickness.clamp(0.0, 10.0),
    }
}

/// `lighting/bend.wgsl`'s `SPHERE`.
pub(crate) const REFRACTION_SPHERE: u32 = 3;

/// Beside the model's own bits (`lighting/bend.wgsl`'s `TRACED`).
pub(crate) const REFRACTION_TRACED: u32 = 4;

/// Metres: HDRP's thin refraction slab (`Lit.hlsl`'s `REFRACTION_THIN_DISTANCE`, 5 mm).
const REFRACTION_THIN_DISTANCE: f32 = 0.005;

/// Per metre, HDRP's `TransmittanceColorAtDistanceToAbsorption` with its 1e-4 on both; w is
/// `thickness`.
fn absorption(color: [f32; 3], distance: f32, thickness: f32) -> [f32; 4] {
    let k = |c: f32| -(c + 1e-4).ln().min(0.0) / distance.max(1e-4);
    [k(color[0]), k(color[1]), k(color[2]), thickness]
}

pub(crate) fn solid_object(
    scene: &Scene,
    id: u32,
    (model_matrix, centre): (Mat4, Vec3),
    capture: &crate::ibl::cubemap_capture::CaptureMode,
    lightmaps: &Lightmaps,
    density_view: bool,
) -> ObjectData {
    let (use_sh, sh) = entity_probe_sh(scene, id, centre, capture);
    let entry = scene.lightmaps.get(id);
    let lightmap = entry.and_then(|l| Some((l, lightmaps.page(l.page)?)));
    // Sizing a density is paid only while a camera draws `LightmapDensity`; otherwise edge 0.
    let density = match density_view {
        true => rusty_lighting::lightmap::BakeScene::density(
            scene,
            id,
            &scene.lighting_settings.lightmaps.sanitized(),
        ),
        false => Default::default(),
    };
    ObjectData {
        model_matrix: model_matrix.to_cols_array(),
        use_sh,
        lightmap_page: lightmap.map_or(0, |(l, _)| l.page + 1),
        lightmap_directional: u32::from(lightmap.is_some_and(|(_, p)| p.directional)),
        lightmap_st: lightmap.map_or([0.0; 4], |(l, p)| l.scale_offset.map(|v| v * p.scale)),
        in_bake: pack_in_bake(
            scene.lightmaps.holds_bake() && bakes_mesh(scene, id),
            density,
        ) | pack_detail_shift(super::detail::place_hash(scene, id)),
        sh,
        occlusion: probe_occlusion_at(scene, centre),
    }
}

fn material_color_tint(material: Option<&MaterialAsset>) -> [f32; 4] {
    if let Some(mat) = material {
        let a = if mat.is_transparent() { mat.alpha } else { 1.0 };
        return [mat.base_color[0], mat.base_color[1], mat.base_color[2], a];
    }
    [1.0, 1.0, 1.0, 1.0]
}

/// `ObjectData::use_sh` of a mesh that reads no probes itself, for `rt::shade` to light its ray
/// mesh by.
const SH_FOR_RAY_MESH: u32 = 2;

fn entity_probe_sh(
    scene: &Scene,
    id: u32,
    centre: Vec3,
    capture: &crate::ibl::cubemap_capture::CaptureMode,
) -> (u32, [[f32; 4]; 9]) {
    if !scene.world.is_static(id) {
        return probe_sh_at(scene, centre);
    }
    let mesh = scene.world.mesh(id).filter(|_| !capture.static_only);
    match mesh {
        Some(m) if m.reads_probes() => probe_sh_at(scene, centre),
        Some(m) if m.named_ray_mesh().is_some() => sh_for_ray_mesh(scene, centre),
        _ => (0, [[0.0; 4]; 9]),
    }
}

fn sh_for_ray_mesh(scene: &Scene, centre: Vec3) -> (u32, [[f32; 4]; 9]) {
    let (sampled, sh) = probe_sh_at(scene, centre);
    (sampled * SH_FOR_RAY_MESH, sh)
}

/// For one whose mesh names no ray mesh and is given one.
pub(crate) fn light_stand_in(
    scene: &Scene,
    centre: Vec3,
    capture: &crate::ibl::cubemap_capture::CaptureMode,
    object: &mut ObjectData,
) {
    if object.use_sh == 0 && !capture.static_only {
        (object.use_sh, object.sh) = sh_for_ray_mesh(scene, centre);
    }
}

pub(crate) fn probe_sh_at(scene: &Scene, position: glam::Vec3) -> (u32, [[f32; 4]; 9]) {
    match scene.sample_probes(position) {
        Some(probe) => {
            let mut sh = [[0.0f32; 4]; 9];
            for (i, c) in probe.coeffs.iter().enumerate() {
                sh[i] = [c[0], c[1], c[2], 0.0];
            }
            (1, sh)
        }
        None => (0, [[0.0; 4]; 9]),
    }
}

pub(crate) fn probe_occlusion_at(scene: &Scene, position: glam::Vec3) -> [f32; 4] {
    if scene.lightmaps.channels.is_empty() {
        return [1.0; 4];
    }
    let o = scene
        .sample_probe_occlusion(position)
        .unwrap_or(glam::Vec4::ONE);
    match o.is_finite() {
        true => o.clamp(glam::Vec4::ZERO, glam::Vec4::ONE).to_array(),
        false => [1.0; 4],
    }
}

#[cfg(test)]
#[path = "uniforms_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "probe_sh_tests.rs"]
mod probe_sh_tests;

#[cfg(test)]
#[path = "mapping_tests.rs"]
mod mapping_tests;

#[cfg(test)]
#[path = "temporal_tests.rs"]
mod temporal_tests;
