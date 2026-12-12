//! stored-format: Unity's multi-scene editing. Each loaded scene saves to its own file.

mod bake;
mod document;
mod library;
mod reload;
mod set;
mod unload;

pub(crate) use bake::file_lightmaps;
pub use bake::{
    refuse_several_for_bake, refuse_several_in_play, refuse_several_loaded, save_occlusion,
    save_scene_lightmaps,
};
pub use reload::reload_loaded;
pub use set::{rejoin, reopen_loaded, LoadedSet};
pub use unload::unload;

use crate::load::additive::{join_prepared, Joined};
use crate::load::prepare::PreparedScene;
use rusty_scene::Scene;

/// Edit mode's additive load: `path` joins now, outside Undo; a file already loaded is refused.
pub fn load_additive(
    scene: &mut Scene,
    base: Option<String>,
    path: &str,
) -> Result<Joined, String> {
    let loaded = scene.loaded.paths(base.as_deref()).into_iter().flatten();
    if let Some(open) = loaded.into_iter().find(|open| same_file(open, path)) {
        return Err(format!("'{open}' is already loaded"));
    }
    let text = rusty_scene::io::read_text(path)?;
    let data = rusty_scene::parse_scene_text(&text, path)?;
    let document = rusty_scene::rehydrate::RehydratedScene::new(data);
    let sidecars = crate::load::prepare::SceneSidecars::read(path);
    let prepared = PreparedScene::new(path.to_string(), document, sidecars);
    let (_, joined) = scene.unrecorded(|scene| join_additive(scene, base, prepared));
    scene.record_disk_text_also(path, text);
    Ok(joined)
}

/// However `path` is spelled (`./`, a symlink); the handle and its loaded spelling.
pub fn loaded_at(scene: &Scene, path: &str) -> Option<(u32, String)> {
    let handles = scene.loaded.handles().into_iter();
    let found = handles.filter_map(|h| Some((h, scene.loaded.path_of(h)?.to_string())));
    found
        .clone()
        .find(|(_, open)| open == path)
        .or_else(|| found.into_iter().find(|(_, open)| same_file(open, path)))
}

pub fn same_file(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let real = |p: &str| std::fs::canonicalize(p).ok();
    real(a).is_some_and(|a| Some(a) == real(b))
}

/// Edit mode and Play: before it, the World becomes its first scene, `base`.
pub fn join_additive(
    scene: &mut Scene,
    base: Option<String>,
    prepared: PreparedScene,
) -> (u32, Joined) {
    scene.open_loaded(base);
    let path = prepared.path().to_string();
    let mut joined = join_prepared(scene, prepared);
    let file = std::mem::take(&mut joined.file);
    let settings = joined.settings.clone();
    let handle = scene.join_loaded(None, path, settings, &joined.roots, file);
    scene.park_bakes(handle, std::mem::take(&mut joined.probes));
    let lightmaps = std::mem::take(&mut joined.lightmaps);
    joined.clashes = scene.join_lightmaps(handle, lightmaps);
    (handle, joined)
}

pub fn add_empty(scene: &mut Scene, base: Option<String>, path: String) -> u32 {
    let empty = crate::serialize::to_scene_data(&Scene::new());
    scene.add_empty_scene(base, path, empty)
}

pub(crate) fn save_one(scene: &Scene, handle: u32, path: &str) -> Result<(), String> {
    save_member(scene, handle, path)?;
    note_if_clean(scene);
    Ok(())
}

fn note_if_clean(scene: &Scene) {
    if !any_unsaved(scene) {
        scene.note_saved();
    }
}

pub fn any_unsaved(scene: &Scene) -> bool {
    scene.loaded.paths(None).into_iter().any(|p| match p {
        None => true,
        Some(p) => crate::io::has_unsaved_edits(scene, &p),
    })
}

fn save_member(scene: &Scene, handle: u32, path: &str) -> Result<(), String> {
    let doc = document::document(scene, handle).ok_or("that scene is not loaded")?;
    for line in &doc.dropped {
        log::warn!(
            "[Scene] {path}: {line}: not written, as no reference crosses scenes in a saved file"
        );
    }
    let mut data = doc.data;
    crate::io::relative_scripts(&mut data);
    let json = serde_json::to_string_pretty(&data)
        .map_err(|e| format!("Failed to serialize scene: {e}"))?;
    // lint: allow(asset-write) a scene document, read whole on load
    rusty_core::fs::write_atomic(std::path::Path::new(path), json.as_bytes())
        .map_err(|e| format!("Failed to write scene file: {e}"))?;
    scene.record_disk_text_also(path, json);
    let file = scene
        .loaded
        .file(handle)
        .ok_or("that scene is not loaded")?;
    file.keep(&doc.ids, doc.next_written);
    file.hold_names(doc.materials, doc.meshes);
    // The World's bakes are the first scene's.
    if file.carried.is_none() {
        let own = document::own_occlusion(scene, handle, (&doc.ids, doc.next_written));
        rusty_scene::lighting::occlusion::save_sidecar_of(scene, path, own.as_ref())?;
        let (own, _) = scene.probes_of(handle).ok_or("that scene is not loaded")?;
        rusty_scene::lighting::io::save_sh_sidecar_of(own, path)?;
        rusty_scene::nav_settings::save_navmesh(scene, path)?;
    }
    Ok(())
}

/// Save As: the active scene's file becomes `path`, unless a loaded one is there.
pub fn save_as(scene: &mut Scene, path: &str) -> Result<String, String> {
    if scene.is_playing() {
        return Err(crate::io::SAVE_IN_PLAY.to_string());
    }
    if let Some((handle, open)) = loaded_at(scene, path) {
        save_one(scene, handle, &open)?;
        return Ok(open);
    }
    let handle = scene.loaded.active();
    let old = scene.loaded.path_of(handle).map(str::to_string);
    save_member(scene, handle, path)?;
    scene.loaded.rename(handle, path);
    if let Some(old) = old.filter(|o| o != path) {
        scene.forget_disk_text_at(&old);
    }
    // After the rename, which drops the old path.
    note_if_clean(scene);
    Ok(path.to_string())
}

pub(crate) fn member_data(scene: &Scene, path: &str) -> Option<rusty_scene::SceneData> {
    let (handle, _) = loaded_at(scene, path)?;
    let mut data = document::document(scene, handle)?.data;
    crate::io::relative_scripts(&mut data);
    Some(data)
}

/// Each unsaved open scene's file (`None`: never saved) and text, sidecars aside.
pub fn unsaved_documents(
    scene: &Scene,
    current: Option<&str>,
) -> Result<Vec<(Option<String>, String)>, String> {
    if scene.loaded.active_of_set().is_none() {
        if current.is_some_and(|path| !crate::io::has_unsaved_edits(scene, path)) {
            return Ok(Vec::new());
        }
        return Ok(vec![(
            current.map(str::to_string),
            crate::io::scene_json(scene)?,
        )]);
    }
    let mut unsaved = Vec::new();
    for handle in scene.loaded.handles() {
        let path = scene.loaded.path_of(handle).map(str::to_string);
        if path
            .as_deref()
            .is_some_and(|p| !crate::io::has_unsaved_edits(scene, p))
        {
            continue;
        }
        let Some(doc) = document::document(scene, handle) else {
            continue;
        };
        let mut data = doc.data;
        crate::io::relative_scripts(&mut data);
        let text = serde_json::to_string_pretty(&data)
            .map_err(|e| format!("Failed to serialize scene: {e}"))?;
        unsaved.push((path, text));
    }
    Ok(unsaved)
}

/// `Scene.Save()` and File ▸ Save; an error names each scene not written.
pub fn save_all(scene: &Scene, current: Option<&str>) -> Result<Vec<String>, String> {
    if scene.loaded.handles().is_empty() {
        let path = current.ok_or("no path given and no current scene file is set")?;
        crate::io::save_to_file(scene, path)?;
        return Ok(vec![path.to_string()]);
    }
    if scene.is_playing() {
        return Err(crate::io::SAVE_IN_PLAY.to_string());
    }
    let mut saved = Vec::new();
    let mut failed = Vec::new();
    for handle in scene.loaded.handles() {
        let Some(path) = scene.loaded.path_of(handle) else {
            failed
                .push("a loaded scene has no file yet: save it with Scene.Save(path)".to_string());
            continue;
        };
        match save_member(scene, handle, path) {
            Ok(()) => saved.push(path.to_string()),
            Err(why) => failed.push(format!("{path}: {why}")),
        }
    }
    if !failed.is_empty() {
        return Err(failed.join("; "));
    }
    scene.note_saved();
    Ok(saved)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod lightmap_tests;

#[cfg(test)]
mod round_tests;

#[cfg(test)]
mod unsaved_docs_tests;
