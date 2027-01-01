use std::collections::{BTreeMap, BTreeSet};

use crate::debug_meshes::{has_geometry, stale_uploads, UploadCandidate};
use crate::draw::map_slots::material_maps;
use crate::gpu::textures::TextureKind;
use crate::passes::shadows::Casting;
use crate::MeshId;
use rusty_asset::MapRef;
use rusty_components::particle::CollisionSource;
use rusty_components::{CollisionResponse, Entity, MaterialAsset, Ssr, SsrTracing};
use rusty_core::settings::quality::EffectQuality;
use rusty_scene::serialize::SceneData;

#[derive(Debug, PartialEq)]
pub(super) enum Item {
    Mesh(usize),
    Texture(MapRef, TextureKind),
    Lightmaps,
    /// A mesh's ray tree, when anything traces rays: built before the first traced frame.
    RayMesh(usize),
    RayShape(String),
    Shader(String),
    Material(String),
    UiTexture(MapRef),
    /// A texture camera's target.
    RenderTexture(String, (u32, u32)),
    ShadowMaps(Casting),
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
    let sprites = data.entities.iter().flat_map(loose_materials);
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
    items.extend(render_textures(data));
    let casting = Casting::of_document(data);
    if casting.any() {
        items.push(Item::ShadowMaps(casting));
    }
    let drawn = |e: &&Entity| e.mesh.is_some();
    let objects = data.entities.iter().filter(drawn).count() as u32;
    if objects > 0 {
        let materials = worn.len() as u32 + 1; // and the default's
        items.push(Item::Records { objects, materials });
    }
    items
}

/// A piece has no volume to say rays run. Without `moving`, statics only.
pub(super) fn joins_traced(items: &mut Vec<Item>, data: &SceneData, moving: bool) {
    let missing: Vec<Item> = hit_meshes(data, moving)
        .into_iter()
        .filter(|i| !items.contains(i))
        .collect();
    items.extend(missing);
}

pub(super) fn shaders(items: &[Item]) -> impl Iterator<Item = String> + '_ {
    items.iter().filter_map(|item| match item {
        Item::Shader(name) => Some(name.clone()),
        _ => None,
    })
}

fn render_textures(data: &SceneData) -> impl Iterator<Item = Item> {
    let targets = data.entities.iter().filter(|e| e.active);
    let targets = targets.filter_map(|e| e.camera.as_ref()?.target_texture.as_ref());
    let targets: BTreeMap<String, (u32, u32)> = targets
        .map(|t| (t.path(), (t.width.max(1), t.height.max(1))))
        .collect();
    let targets = targets.into_iter();
    targets.map(|(path, size)| Item::RenderTexture(path, size))
}

fn worn(data: &SceneData) -> BTreeSet<&str> {
    let materials = data.entities.iter().filter_map(|e| e.material.as_ref());
    let worn = materials.flat_map(|m| m.materials.iter());
    worn.map(String::as_str).collect()
}

/// What a particle or a clump of grass wears.
fn loose_materials(e: &Entity) -> impl Iterator<Item = &str> {
    let emitted = e.particles.iter().map(|p| &p.render.material);
    let grown = e.grass_renderer.iter().map(|g| &g.material);
    emitted.chain(grown).filter_map(|m| m.as_deref())
}

fn ui_textures(e: &Entity) -> Vec<MapRef> {
    let image = e.image.iter();
    let image = image.flat_map(|i| [&i.texture, &i.override_texture]);
    let sprites = e.selectable.iter().flat_map(|s| s.sprites.iter());
    image.chain(sprites).flatten().cloned().collect()
}

fn sprite_textures(e: &Entity) -> Vec<MapRef> {
    let particles = e.particles.iter();
    let particles = particles.flat_map(|p| [&p.texture, &p.trails.style.texture]);
    let trail = e.trail.iter().map(|t| &t.style.texture);
    let line = e.line.iter().map(|l| &l.style.texture);
    let all = particles.chain(trail).chain(line);
    all.flatten().cloned().collect()
}

fn refracts(data: &SceneData) -> bool {
    let worn = worn(data);
    let mut worn = worn.iter().filter_map(|m| data.materials.get(*m));
    worn.any(MaterialAsset::traces_refraction)
}

/// Rigid moving ones too, unless SSR alone traces and each such volume's `Custom` values
/// leave them out (the running preset is not known here).
fn ray_meshes(data: &SceneData) -> Vec<Item> {
    let volumes = || (data.entities.iter()).filter_map(|e| e.post_processing.as_ref());
    let tracing: Vec<&Ssr> = (volumes().map(|v| &v.ssr))
        .filter(|s| s.active && s.tracing == SsrTracing::Mixed)
        .collect();
    let caches = volumes().any(|v| v.surface_cache.active);
    let emitted = data.entities.iter().filter_map(|e| e.particles.as_ref());
    let particles = emitted.into_iter().any(|p| {
        p.on_gpu()
            && p.collision != CollisionResponse::None
            && p.collision_source == CollisionSource::Static
    });
    let bent = refracts(data);
    if tracing.is_empty() && !caches && !particles && !bent {
        return Vec::new();
    }
    let hits = |s: &&Ssr| s.quality != EffectQuality::Custom || s.trace_dynamic_objects;
    let moving = caches || bent || tracing.iter().any(hits);
    hit_meshes(data, moving)
}

fn hit_meshes(data: &SceneData, moving: bool) -> Vec<Item> {
    let mut seen = BTreeSet::new();
    let hit = |e: &&Entity| e.is_static || moving;
    let shapes: BTreeSet<&str> = (data.entities.iter().filter(hit))
        .filter_map(|e| e.mesh.as_ref()?.named_ray_mesh())
        .collect();
    let shapes = shapes.into_iter().map(|s| Item::RayShape(s.to_string()));
    let meshes = (data.entities.iter().enumerate())
        .filter_map(|(i, e)| Some((i, e.is_static, e.mesh.as_ref()?)))
        .filter(|(_, _, m)| m.named_ray_mesh().is_none())
        .filter(|(_, is_static, m)| *is_static || (moving && !m.is_skinned()))
        .map(|(i, _, m)| (i, m));
    meshes
        .filter(|(_, m)| has_geometry(&m.vertices, &m.indices))
        .filter(|(_, m)| seen.insert((MeshId::from_mesh(m), m.revision)))
        .map(|(i, _)| Item::RayMesh(i))
        .chain(shapes)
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
