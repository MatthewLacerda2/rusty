//! `Scene.Unload` and the editor's: in edit mode the file's record and the library entries
//! only it brought leave too; Play changes the World alone, which Stop puts back.

use std::collections::{BTreeMap, BTreeSet};

use rusty_scene::runtime::membership::file::SceneFile;

use rusty_scene::Scene;

/// The active path after it. In edit mode the whole of it is outside Undo: the active
/// scene's settings it swaps in and the library entries it drops are no level step.
pub fn unload(scene: &mut Scene, handle: u32) -> Result<Option<String>, String> {
    if scene.is_playing() {
        return scene.unload_scene(handle);
    }
    scene.unrecorded(|scene| scene.keeping_marks(|scene| unload_editing(scene, handle)))
}

fn unload_editing(scene: &mut Scene, handle: u32) -> Result<Option<String>, String> {
    let path = scene.loaded.path_of(handle).map(str::to_string);
    let (materials, meshes) = only_its(scene, handle);
    let never_saved = never_saved(scene, handle, &materials, &meshes);
    let now = scene.unload_scene(handle)?;
    // What a staying entity uses (a root moved out of it) stays.
    crate::authoring::material::drop_unused(scene, &materials);
    for name in &meshes {
        if scene.mesh_users(name).is_empty() {
            scene.meshes.remove(name);
        }
    }
    let (materials, meshes) = never_saved;
    let gone: Vec<&String> = (materials
        .iter()
        .filter(|n| !scene.materials.contains_key(*n)))
    .chain(meshes.iter().filter(|n| !scene.meshes.contains_key(*n)))
    .collect();
    if !gone.is_empty() {
        let from = path.as_deref().unwrap_or("an unsaved scene");
        log::warn!(
            "[Scene] unloading '{from}' drops library entries never saved to a file: {gone:?}"
        );
    }
    if let Some(path) = path.filter(|p| scene.loaded.handle_of(p).is_none()) {
        scene.forget_disk_text_at(&path);
    }
    Ok(now)
}

/// What `handle` takes that its file never held.
fn never_saved(
    scene: &Scene,
    handle: u32,
    materials: &[String],
    meshes: &[String],
) -> (Vec<String>, Vec<String>) {
    let Some(file) = scene.loaded.file(handle) else {
        return Default::default();
    };
    let unheld = |names: &[String], held: BTreeMap<String, String>| {
        let names = names.iter().filter(|n| !held.contains_key(*n));
        names.cloned().collect::<Vec<String>>()
    };
    (
        unheld(materials, file.materials()),
        unheld(meshes, file.meshes()),
    )
}

/// The materials and meshes only `handle`'s file holds, or would on a save.
fn only_its(scene: &Scene, handle: u32) -> (Vec<String>, Vec<String>) {
    let Some(doc) = super::document::document(scene, handle) else {
        return Default::default();
    };
    let others = scene.loaded.handles().into_iter().filter(|&h| h != handle);
    let others: Vec<_> = others.filter_map(|h| scene.loaded.file(h)).collect();
    let held = |own: BTreeMap<String, String>,
                names: fn(&SceneFile) -> BTreeMap<String, String>| {
        let elsewhere: BTreeSet<String> =
            others.iter().flat_map(|&f| names(f).into_keys()).collect();
        let own = own.into_keys().filter(|k| !elsewhere.contains(k));
        own.collect::<Vec<String>>()
    };
    (
        held(doc.materials, SceneFile::materials),
        held(doc.meshes, SceneFile::meshes),
    )
}

#[cfg(test)]
#[path = "unload_tests.rs"]
mod tests;
