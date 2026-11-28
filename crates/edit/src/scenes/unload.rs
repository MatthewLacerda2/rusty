//! `Scene.Unload` and the editor's: in edit mode the file's record and the library entries
//! only it brought leave too; Play changes the World alone, which Stop puts back.

use std::collections::{BTreeMap, BTreeSet};

use rusty_scene::runtime::membership::file::SceneFile;

use rusty_scene::Scene;

/// The active path after it.
pub fn unload(scene: &mut Scene, handle: u32) -> Result<Option<String>, String> {
    let path = scene.loaded.path_of(handle).map(str::to_string);
    let editing = !scene.is_playing();
    let (materials, meshes) = match editing {
        true => only_its(scene, handle),
        false => Default::default(),
    };
    let now = scene.unload_scene(handle)?;
    if !editing {
        return Ok(now);
    }
    // What a staying entity uses (a root moved out of it) stays.
    crate::authoring::material::drop_unused(scene, &materials);
    for name in meshes {
        if scene.mesh_users(&name).is_empty() {
            scene.meshes.remove(&name);
        }
    }
    if let Some(path) = path.filter(|p| scene.loaded.handle_of(p).is_none()) {
        scene.forget_disk_text_at(&path);
    }
    Ok(now)
}

/// The materials and meshes only `handle`'s file holds.
fn only_its(scene: &Scene, handle: u32) -> (Vec<String>, Vec<String>) {
    let Some(file) = scene.loaded.file(handle) else {
        return Default::default();
    };
    let others = scene.loaded.handles().into_iter().filter(|&h| h != handle);
    let others: Vec<_> = others.filter_map(|h| scene.loaded.file(h)).collect();
    let held = |names: fn(&SceneFile) -> &BTreeMap<String, String>| {
        let elsewhere: BTreeSet<&String> = others.iter().flat_map(|&f| names(f).keys()).collect();
        let own = names(file).keys().filter(|k| !elsewhere.contains(k));
        own.cloned().collect::<Vec<String>>()
    };
    (held(|f| &f.materials), held(|f| &f.meshes))
}

#[cfg(test)]
#[path = "unload_tests.rs"]
mod tests;
