//! What a lightmap bake reads, hashed: mirrors `BakeScene::gather`, so a field it starts
//! reading joins here.

use glam::{Mat4, Vec3};

use super::{BakedInputs, Print, SceneInputs};
use crate::lighting::lightmap_set::{bakes_light, bakes_mesh};
use crate::lighting::settings::BakeSettings;
use crate::rules::material::{uv_st, world_scale};
use crate::runtime::membership::Member;
use crate::{AmbientMode, AmbientSettings, LightType, Scene, SkySettings};
use rusty_components::mesh::{clip_runs, material_runs};
use rusty_components::{MaterialAsset, MeshComponent, RenderFace, RenderMode};
use rusty_core::hash::Content;

impl BakedInputs {
    pub fn of(scene: &Scene, settings: &BakeSettings) -> Self {
        let world = &scene.world;
        let meshes = world.ids_with_mesh().into_iter();
        let meshes = meshes.filter_map(|id| Some((id, mesh_print(scene, id, &Part::hash)?)));
        let lights = world.ids_with_light().into_iter();
        let lights = lights.filter_map(|id| Some((id, light_print(scene, id)?)));
        Self {
            scene: Some(scene_inputs(scene, settings)),
            meshes: meshes.collect(),
            lights: lights.collect(),
        }
    }
}

pub fn scene_inputs(scene: &Scene, settings: &BakeSettings) -> SceneInputs {
    SceneInputs {
        settings: *settings,
        diffuse_model: scene.lighting_settings.diffuse_model,
        mixed_lighting_mode: scene.lighting_settings.mixed_lighting_mode,
        environment: environment(scene),
    }
}

pub fn mesh_print(
    scene: &Scene,
    id: u32,
    part: &dyn Fn(Part, &MeshComponent) -> u64,
) -> Option<Print> {
    if !bakes_mesh(scene, id) {
        return None;
    }
    let mesh = scene.world.mesh(id)?;
    let mut shape = Content::default();
    shape.write(&part(Part::Geometry, &mesh).to_le_bytes());
    shape.write(mesh.cast_shadows.name().as_bytes());
    shape.write(mesh.receive_gi.name().as_bytes());
    shape.write(&mesh.scale_in_lightmap.to_bits().to_le_bytes());
    if scene.world.has_light(id) {
        shape.write(b"light");
    }
    let ranges = clip_runs(mesh.index_ranges(), mesh.indices.len() as u32);
    let slots = scene.world.material(id).map(|m| m.materials.len());
    for (slot, range) in material_runs(ranges, slots) {
        [slot as u32, range.start, range.end]
            .iter()
            .for_each(|n| shape.write(&n.to_le_bytes()));
        let material = slots.and_then(|_| scene.material_entry_at(id, slot).map(|(_, m)| m));
        surface(&mut shape, material);
        if let Some(m) = material {
            skin(&mut shape, m, &|p| part(p, &mesh));
            if !scene.world.has_light(id) {
                shader(&mut shape, m, &|p| part(p, &mesh));
            }
        }
    }
    Some(Print {
        pose: matrix(scene.world.local_to_world(id)),
        shape: shape.finish(),
    })
}

pub fn light_print(scene: &Scene, id: u32) -> Option<Print> {
    if !bakes_light(scene, id) {
        return None;
    }
    let light = scene.world.light(id)?;
    let mut shape = Content::default();
    shape.write(format!("{:?} {:?}", light.light_type, light.effective_mode()).as_bytes());
    let floats = [
        light.color.x,
        light.color.y,
        light.color.z,
        light.intensity,
        light.range,
        light.inner_cone,
        light.outer_cone,
        light.area_size.x,
        light.area_size.y,
    ];
    floats
        .iter()
        .for_each(|f| shape.write(&f.to_bits().to_le_bytes()));
    Some(Print {
        pose: matrix(scene.world.local_to_world(id)),
        shape: shape.finish(),
    })
}

/// Hashed apart, as a [`super::Watch`] keeps each by the mesh's revision.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Geometry,
    /// 0 where none fades.
    Alpha,
    Uvs,
}

impl Part {
    pub fn hash(self, mesh: &MeshComponent) -> u64 {
        let mut hash = Content::default();
        match self {
            Self::Geometry => return geometry(mesh),
            Self::Alpha if mesh.vertices.iter().all(|v| v.color[3] == u8::MAX) => return 0,
            Self::Alpha => (mesh.vertices.iter()).for_each(|v| hash.write(&v.color[3..])),
            Self::Uvs => (mesh.vertices.iter().flat_map(|v| v.tex_coords))
                .for_each(|f| hash.write(&f.to_bits().to_le_bytes())),
        }
        hash.finish()
    }
}

fn geometry(mesh: &MeshComponent) -> u64 {
    let mut hash = Content::default();
    for v in &mesh.vertices {
        let floats = v.position.iter().chain(&v.normal).chain(&v.lightmap_uv);
        floats.for_each(|f| hash.write(&f.to_bits().to_le_bytes()));
    }
    // Only where a colour tints: an uncoloured mesh keeps its print.
    if mesh.has_vertex_colors() {
        (mesh.vertices.iter()).for_each(|v| hash.write(&v.color[..3]));
    }
    mesh.indices
        .iter()
        .for_each(|i| hash.write(&i.to_le_bytes()));
    hash.finish()
}

/// No name, texture's pixels nor shader's module.
fn surface(hash: &mut Content, material: Option<&MaterialAsset>) {
    let Some(m) = material else {
        hash.write(b"none");
        return;
    };
    let floats = m.base_color.iter().chain(&m.emissive);
    floats.for_each(|f| hash.write(&f.to_bits().to_le_bytes()));
    let more = [m.alpha, m.occlusion_amount()];
    more.iter()
        .for_each(|f| hash.write(&f.to_bits().to_le_bytes()));
    hash.write(&[u8::from(m.is_transparent())]);
    if m.is_transparent() {
        hash.write(m.blend_mode.name().as_bytes());
        hash.write(&[u8::from(m.preserve_specular)]);
    }
    if m.render_face != RenderFace::Front {
        hash.write(m.render_face.name().as_bytes());
    }
    for map in [&m.base_color_map, &m.emissive_map, &m.occlusion_map] {
        hash.write(map.as_ref().map_or("", |m| m.as_str()).as_bytes());
        hash.write(&[0]);
    }
}

fn skin(hash: &mut Content, m: &MaterialAsset, part: &dyn Fn(Part) -> u64) {
    if m.render_mode == RenderMode::Opaque {
        return;
    }
    hash.write(&part(Part::Alpha).to_le_bytes());
    if m.render_mode == RenderMode::Cutout {
        hash.write(m.uv_mapping.name().as_bytes());
        let numbers = [m.alpha_cutoff, world_scale(m)];
        let floats = numbers.into_iter().chain(uv_st(m));
        floats.for_each(|f| hash.write(&f.to_bits().to_le_bytes()));
        hash.write(&part(Part::Uvs).to_le_bytes());
    }
}

fn shader(hash: &mut Content, m: &MaterialAsset, part: &dyn Fn(Part) -> u64) {
    let Some(name) = &m.shader else {
        return;
    };
    let places = (
        m.uv_mapping.name(),
        world_scale(m),
        m.blend_sharpness,
        uv_st(m),
    );
    let read = (name, &m.shader_params, &m.shader_textures, places);
    hash.write(format!("{read:?}").as_bytes());
    hash.write(&part(Part::Uvs).to_le_bytes());
}

fn matrix(m: Mat4) -> u64 {
    let mut hash = Content::default();
    let cols = m.to_cols_array();
    cols.iter()
        .for_each(|f| hash.write(&f.to_bits().to_le_bytes()));
    hash.finish()
}

/// `Scene::drawn_ambient`'s inputs, unprojected, over the active scene's own lights.
fn environment(scene: &Scene) -> u64 {
    let active = scene.active_handle();
    let own = |id: &u32| match scene.member_of(*id) {
        Some(Member::Scene(handle)) => handle.is_none() || handle == active,
        Some(Member::DontDestroyOnLoad) | None => false,
    };
    let lights: Vec<u32> = scene
        .world
        .ids_with_light()
        .into_iter()
        .filter(own)
        .collect();
    environment_of(scene, &scene.settings_view(), &lights)
}

/// `handle`'s own settings and environment while another scene is active: what its file is
/// checked against when it is loaded alone, so its Ambient light is only one of its members.
pub fn kept_inputs(scene: &Scene, handle: u32) -> Option<SceneInputs> {
    let kept = scene.loaded.kept_settings(handle)?;
    let own = |id: &u32| scene.member_of(*id) == Some(Member::Scene(Some(handle)));
    let lights: Vec<u32> = scene
        .world
        .ids_with_light()
        .into_iter()
        .filter(own)
        .collect();
    let view = EnvironmentView {
        ambient: &kept.ambient,
        color: kept.ambient_color,
        intensity: kept.ambient_intensity,
        skybox_path: &kept.skybox_path,
        sky: &kept.sky,
    };
    Some(SceneInputs {
        settings: kept.lighting_settings.lightmaps,
        diffuse_model: kept.lighting_settings.diffuse_model,
        mixed_lighting_mode: kept.lighting_settings.mixed_lighting_mode,
        environment: environment_of(scene, &view, &lights),
    })
}

/// The fields of a scene's settings the environment reads.
struct EnvironmentView<'a> {
    ambient: &'a AmbientSettings,
    color: Vec3,
    intensity: f32,
    skybox_path: &'a str,
    sky: &'a SkySettings,
}

impl Scene {
    fn settings_view(&self) -> EnvironmentView<'_> {
        EnvironmentView {
            ambient: &self.ambient,
            color: self.ambient_color,
            intensity: self.ambient_intensity,
            skybox_path: &self.skybox_path,
            sky: &self.sky,
        }
    }
}

fn environment_of(scene: &Scene, view: &EnvironmentView, lights: &[u32]) -> u64 {
    let world = &scene.world;
    let ambient_light = lights.iter().filter_map(|&id| {
        let light = world.light(id)?;
        let on = light.light_type == LightType::Ambient && world.is_active_in_hierarchy(id);
        on.then(|| (light.color, light.intensity))
    });
    let text = match ambient_light.last() {
        Some((color, intensity)) => format!("light {color:?} {intensity:?}"),
        None => {
            let (color, intensity, a) = (view.color, view.intensity, view.ambient);
            let mode = match a.mode {
                AmbientMode::Color => String::new(),
                AmbientMode::Gradient => format!("{:?} {:?} {:?}", a.sky, a.equator, a.ground),
                AmbientMode::Skybox => format!("{:?} {:?}", view.skybox_path, view.sky),
            };
            format!("{} {color:?} {intensity:?} {mode}", a.mode.name())
        }
    };
    rusty_core::hash::content(text.as_bytes())
}
