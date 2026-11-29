//! A bake beside the active file: refused with several loaded, but for the lightmap bake, which
//! writes each scene's file; the one scene left writes under its file's ids, as a save does.

use std::collections::BTreeSet;

use crate::io::LightingSave;
use rusty_scene::lighting::lightmap_set::LightmapSet;
use rusty_scene::{Entity, Scene};

pub fn refuse_several_in_play(scene: &Scene, verb: &str) -> Result<(), String> {
    if !scene.is_playing() {
        return Ok(());
    }
    if scene.loaded.several() {
        return Err(format!(
            "{verb} with several scenes loaded runs in edit mode only, where each scene's file \
             can take its new pages: stop Play, load the scenes additively, then bake"
        ));
    }
    refuse_several_for_bake(scene, verb)
}

/// Only the file's `lightmaps` changes on disk: unsaved edits stay unsaved.
pub fn save_scene_lightmaps(scene: &Scene, handle: u32) -> Result<LightingSave, String> {
    if scene.is_playing() {
        return Err(crate::io::SAVE_IN_PLAY.to_string());
    }
    let path = scene.loaded.path_of(handle).ok_or(UNSAVED_FILE)?;
    let own = super::document::document(scene, handle).ok_or("that scene is not loaded")?;
    let own = own.data.lightmaps;
    crate::io::rewrite(scene, path, &|_, data| {
        let on_disk: BTreeSet<u32> = data.entities.iter().map(|e| e.id).collect();
        let mut set = own.clone();
        set.keep_only(&on_disk);
        data.lightmaps = set;
    })
}

const UNSAVED_FILE: &str = "a loaded scene has no file yet: save it with Scene.Save(path)";

/// For a bake whose files name entities: also refused for a lone scene that joined.
pub fn refuse_several_for_bake(scene: &Scene, verb: &str) -> Result<(), String> {
    refuse_several_loaded(scene, verb)?;
    let Some(active) = scene.loaded.active_of_set() else {
        return Ok(());
    };
    let file = scene.loaded.file(active);
    if file.is_none_or(|f| f.carried.is_none()) {
        return Ok(());
    }
    let path = scene.loaded.path_of(active).unwrap_or("an unsaved scene");
    let remedy = match scene.disk_text_at(path) {
        Some(_) => "open it alone first (Scene.Load(path)), then bake",
        None => "save it first (Scene.Save()), open it alone (Scene.Load(path)), then bake",
    };
    Err(format!(
        "{verb}: '{path}' was loaded additively, so its entities hold other ids than its \
         file's: {remedy}"
    ))
}

/// For a bake whose files name no entity (navmesh, cubemaps).
pub fn refuse_several_loaded(scene: &Scene, verb: &str) -> Result<(), String> {
    let Some(active) = scene.loaded.active_of_set() else {
        return Ok(());
    };
    if !scene.loaded.several() {
        return Ok(());
    }
    let others: Vec<String> = (scene.loaded.handles().into_iter())
        .filter(|&h| h != active)
        .map(|h| {
            let path = scene.loaded.path_of(h);
            path.unwrap_or("an unsaved scene").to_string()
        })
        .collect();
    Err(format!(
        "{verb} with several scenes loaded is not supported yet (also loaded: {others:?}): a \
         bake over several loaded scenes comes with baking per scene; unload the others, or \
         bake each with Lighting.GenerateScenes"
    ))
}

/// The first scene, left alone in a set: an entity made after a join has another file id.
fn lone_first(scene: &Scene) -> Option<u32> {
    match scene.loaded.handles()[..] {
        [handle] => (scene.loaded.file(handle)?.carried.is_none()).then_some(handle),
        _ => None,
    }
}

/// Generate Lighting's entries for `document`, the file's entities.
pub(crate) fn file_lightmaps(scene: &Scene, document: &[Entity]) -> LightmapSet {
    let Some(handle) = lone_first(scene) else {
        return crate::serialize::file_lightmaps(scene, document);
    };
    let Some(doc) = super::document::document(scene, handle) else {
        return LightmapSet::default();
    };
    let held: std::collections::BTreeSet<u32> = document.iter().map(|e| e.id).collect();
    let mut set = doc.data.lightmaps;
    set.retain(|id| held.contains(&id));
    set
}

/// Bake Occlusion's sidecar beside `path`.
pub fn save_occlusion(scene: &Scene, path: &str) -> Result<rusty_scene::io::Saved, String> {
    use rusty_scene::lighting::occlusion::{save_sidecar, save_sidecar_of};
    let Some(handle) = lone_first(scene) else {
        return save_sidecar(scene, path);
    };
    let doc = super::document::document(scene, handle).ok_or("that scene is not loaded")?;
    let own = super::document::own_occlusion(scene, handle, (&doc.ids, doc.next_written));
    save_sidecar_of(scene, path, own.as_ref())
}

#[cfg(test)]
#[path = "bake_tests.rs"]
mod tests;
