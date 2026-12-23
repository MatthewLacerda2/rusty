//! stored-format: `Editor.SplitScene`'s output, a base scene, one scene per grid cell and the
//! world manifest naming them, beside the scene it cut
//!
//! The cut reads the scene's file, not the World: `<scene>_base.scene`, `<scene>_<x>_<y>_<z>.scene`
//! (signed cell indices) and `<scene>.world.json`.

mod cut;

use std::path::{Path, PathBuf};

use glam::Vec3;
use rusty_scene::mesh_library::scene_mesh_users;
use rusty_scene::serialize::SceneData;
use rusty_scene::streaming::{Piece, WorldManifest};
use rusty_scene::{Entity, Scene};

/// What a cut wrote.
#[derive(Debug)]
pub struct Split {
    /// The manifest's path, spelled as the source's folder was.
    pub manifest: String,
    pub pieces: usize,
    /// References to an object whole only in another file, which no file writes.
    pub dropped: Vec<String>,
}

/// Cuts the scene file at `path` on a grid of `cell` and writes its pieces, base and manifest.
pub fn split_scene(path: &str, cell: Vec3) -> Result<Split, String> {
    let positive = |v: f32| v.is_finite() && v > 0.0;
    if !(positive(cell.x) && positive(cell.y) && positive(cell.z)) {
        return Err(format!(
            "cell {cell} must be finite and positive on every axis"
        ));
    }
    let mut scene = Scene::new();
    crate::load_from_file(&mut scene, path).map_err(|e| e.to_string())?;
    let mut source = crate::to_scene_data(&scene);
    let cut = cut::cut(&scene, &source.entities, cell);
    let (folder, stem) = place(path)?;
    let base_name = format!("{stem}_base.scene");
    source.selected_entity_id = None;
    source.lightmaps = Default::default();
    source.entities = Vec::new();
    let template = template(&source);
    let mut base = source;
    base.entities = cut.base.entities;
    write(&folder.join(&base_name), &base)?;
    let base_path = folder.join(&base_name).to_string_lossy().into_owned();
    copy_navmesh(path, &base_path)?;
    rusty_scene::lighting::io::save_sh_sidecar_of(&scene.probes, &base_path)?;
    let mut pieces = Vec::new();
    for ([x, y, z], part) in cut.pieces {
        let name = format!("{stem}_{x}_{y}_{z}.scene");
        write(&folder.join(&name), &piece(&template, &base, part.entities))?;
        let (min, max) = part.bounds.unwrap_or_default();
        pieces.push(Piece {
            scene: name,
            min,
            max,
            stand_in: None,
        });
    }
    let count = pieces.len();
    let manifest = WorldManifest {
        base: base_name,
        cell,
        pieces,
    };
    let manifest_path = folder.join(format!("{stem}.world.json"));
    // lint: allow(asset-write) a world manifest, read whole on load
    rusty_core::fs::write_atomic(&manifest_path, manifest.to_json()?.as_bytes())
        .map_err(|e| format!("{}: {e}", manifest_path.display()))?;
    Ok(Split {
        manifest: manifest_path.to_string_lossy().into_owned(),
        pieces: count,
        dropped: cut.dropped,
    })
}

fn place(path: &str) -> Result<(PathBuf, String), String> {
    let file = Path::new(path);
    let stem = file
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or_else(|| format!("{path}: no scene file name"))?;
    let folder = file.parent().unwrap_or(Path::new("")).to_path_buf();
    Ok((folder, stem.to_string()))
}

/// `source` (its entities already taken) with no library or probes: what each piece clones.
fn template(source: &SceneData) -> SceneData {
    SceneData {
        entities: Vec::new(),
        materials: Default::default(),
        meshes: Default::default(),
        probes: Default::default(),
        reflection_probes: Default::default(),
        ..source.clone()
    }
}

/// The template and the library entries its entities use.
fn piece(template: &SceneData, base: &SceneData, entities: Vec<Entity>) -> SceneData {
    let mut data = template.clone();
    for name in entities.iter().flat_map(crate::scenes::material_users) {
        if let Some(material) = base.materials.get(&name) {
            data.materials.insert(name, material.clone());
        }
    }
    let meshes = entities
        .iter()
        .flat_map(|e| scene_mesh_users(e.mesh.as_ref(), e.collider.as_ref()));
    for name in meshes {
        if let Some(mesh) = base.meshes.get(name) {
            data.meshes.insert(name.to_string(), mesh.clone());
        }
    }
    data.entities = entities;
    data
}

fn write(file: &Path, data: &SceneData) -> Result<(), String> {
    let json =
        serde_json::to_string_pretty(data).map_err(|e| format!("{}: {e}", file.display()))?;
    // lint: allow(asset-write) a scene document, read whole on load
    rusty_core::fs::write_atomic(file, json.as_bytes())
        .map_err(|e| format!("{}: {e}", file.display()))
}

/// The navmesh is the base's: always loaded.
fn copy_navmesh(source: &str, base: &str) -> Result<(), String> {
    let from = rusty_scene::nav_settings::navmesh_path(source);
    if !from.is_file() {
        return Ok(());
    }
    let to = rusty_scene::nav_settings::navmesh_path(base);
    std::fs::copy(&from, &to)
        .map(|_| ())
        .map_err(|e| format!("{}: {e}", to.display()))
}

#[cfg(test)]
mod edge_tests;
#[cfg(test)]
mod group_tests;
#[cfg(test)]
mod tests;
