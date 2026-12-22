use std::collections::{BTreeMap, BTreeSet};

use crate::debug_meshes::{has_geometry, stale_uploads, UploadCandidate};
use crate::draw::map_slots::material_maps;
use crate::gpu::textures::TextureKind;
use crate::MeshId;
use rusty_asset::MapRef;
use rusty_components::Entity;
use rusty_scene::serialize::SceneData;

#[derive(Debug, PartialEq)]
pub(super) enum Item {
    Mesh(usize),
    Texture(MapRef, TextureKind),
    Lightmaps,
    /// A static mesh's ray tree, when SSR traces rays (*Mixed*): its first traced frame
    /// takes it instead of building it.
    RayMesh(usize),
    Shader(String),
    Material(String),
    UiTexture(MapRef),
    /// A texture camera's target.
    RenderTexture(String, (u32, u32)),
    /// Room for the scene's object and material records beside the drawing scene's.
    Records {
        objects: u32,
        materials: u32,
    },
}

/// In the order made: what binds a texture or a shader after it, and the workers' last.
pub(super) fn items(data: &SceneData) -> Vec<Item> {
    let mut items = meshes(data);
    let mut seen = BTreeSet::new();
    let mut texture = |map: MapRef, kind: TextureKind| {
        if seen.insert((map.clone(), kind)) {
            items.push(Item::Texture(map, kind));
        }
    };
    let worn = worn(data);
    let sprites = data.entities.iter().filter_map(emitted_material);
    let materials: BTreeSet<&str> = worn.iter().copied().chain(sprites).collect();
    let materials = || materials.iter().filter_map(|m| data.materials.get(*m));
    for (map, kind) in materials().flat_map(|m| material_maps(Some(m))) {
        texture(map, kind);
    }
    if !data.skybox_path.is_empty() {
        texture(MapRef::from(data.skybox_path.as_str()), TextureKind::Colour);
    }
    let ui: BTreeSet<MapRef> = data.entities.iter().flat_map(ui_textures).collect();
    let sprites = data.entities.iter().flat_map(sprite_textures);
    for map in ui.iter().cloned().chain(sprites) {
        texture(map, TextureKind::Colour);
    }
    if !data.lightmaps.pages.is_empty() {
        items.push(Item::Lightmaps);
    }
    items.extend(ray_meshes(data));
    let shaders: BTreeSet<&String> = materials().filter_map(|m| m.shader.as_ref()).collect();
    items.extend(shaders.into_iter().cloned().map(Item::Shader));
    items.extend(ui.into_iter().map(Item::UiTexture));
    let known = worn
        .iter()
        .filter(|name| data.materials.contains_key(**name));
    items.extend(known.map(|name| Item::Material((*name).to_owned())));
    let targets = data.entities.iter().filter(|e| e.active);
    let targets = targets.filter_map(|e| e.camera.as_ref()?.target_texture.as_ref());
    let targets: BTreeMap<String, (u32, u32)> = targets
        .map(|t| (t.path(), (t.width.max(1), t.height.max(1))))
        .collect();
    items.extend(
        targets
            .into_iter()
            .map(|(p, size)| Item::RenderTexture(p, size)),
    );
    let drawn = |e: &&Entity| e.mesh.is_some();
    let objects = data.entities.iter().filter(drawn).count() as u32;
    if objects > 0 {
        let materials = worn.len() as u32 + 1; // and the default's
        items.push(Item::Records { objects, materials });
    }
    items
}

pub(super) fn shaders(items: &[Item]) -> impl Iterator<Item = String> + '_ {
    items.iter().filter_map(|item| match item {
        Item::Shader(name) => Some(name.clone()),
        _ => None,
    })
}

fn worn(data: &SceneData) -> BTreeSet<&str> {
    let materials = data.entities.iter().filter_map(|e| e.material.as_ref());
    let worn = materials.flat_map(|m| m.materials.iter());
    worn.map(String::as_str).collect()
}

fn emitted_material(e: &Entity) -> Option<&str> {
    e.particles.as_ref()?.render.material.as_deref()
}

fn ui_textures(e: &Entity) -> Vec<MapRef> {
    let image = e.image.iter();
    let image = image.flat_map(|i| [&i.texture, &i.override_texture]);
    let sprites = e.selectable.iter().flat_map(|s| s.sprites.iter());
    image.chain(sprites).flatten().cloned().collect()
}

fn sprite_textures(e: &Entity) -> Vec<MapRef> {
    let particles = e.particles.iter().map(|p| &p.texture);
    let trail = e.trail.iter().map(|t| &t.style.texture);
    let line = e.line.iter().map(|l| &l.style.texture);
    let all = particles.chain(trail).chain(line);
    all.flatten().cloned().collect()
}

/// Whether a volume in `data` traces SSR's rays.
fn traces_rays(data: &SceneData) -> bool {
    let volumes = data
        .entities
        .iter()
        .filter_map(|e| e.post_processing.as_ref());
    volumes
        .into_iter()
        .any(|v| v.ssr.active && v.ssr.tracing == rusty_components::SsrTracing::Mixed)
}

fn ray_meshes(data: &SceneData) -> Vec<Item> {
    if !traces_rays(data) {
        return Vec::new();
    }
    let mut seen = BTreeSet::new();
    let statics = data
        .entities
        .iter()
        .enumerate()
        .filter(|(_, e)| e.is_static);
    let meshes = statics.filter_map(|(i, e)| Some((i, e.mesh.as_ref()?)));
    meshes
        .filter(|(_, m)| has_geometry(&m.vertices, &m.indices))
        .filter(|(_, m)| seen.insert((MeshId::from_mesh(m), m.revision)))
        .map(|(i, _)| Item::RayMesh(i))
        .collect()
}

fn meshes(data: &SceneData) -> Vec<Item> {
    let candidates = data.entities.iter().enumerate().filter_map(|(i, e)| {
        let mesh = e.mesh.as_ref()?;
        Some(UploadCandidate {
            id: MeshId::from_mesh(mesh),
            revision: mesh.revision,
            entity: i as u32,
            has_geometry: has_geometry(&mesh.vertices, &mesh.indices),
        })
    });
    let slots = stale_uploads(candidates, |_| None).into_values();
    slots.map(|(_, i)| Item::Mesh(i as usize)).collect()
}
