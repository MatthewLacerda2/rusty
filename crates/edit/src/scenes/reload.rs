//! The editor's follow with several scenes loaded: one file changed on disk. The World is built
//! again in load order, the changed scene from its file and every other from its live document,
//! so their unsaved edits stay, but for a reference into another scene: lost, with a warning.

use crate::io::LoadError;
use rusty_scene::rehydrate::RehydratedScene;
use rusty_scene::serialize::SceneData;
use rusty_scene::Scene;

use crate::load::prepare::{PreparedScene, SceneSidecars};

struct Part {
    path: Option<String>,
    data: SceneData,
    /// What the file held when the engine last read or wrote it.
    text: Option<String>,
    edited: bool,
}

/// Each loaded scene's document, taken before the World is built again.
fn parts(scene: &Scene, handles: &[u32], changed: &str, fresh: (String, SceneData)) -> Vec<Part> {
    let mut fresh = Some(fresh);
    let mut parts = Vec::with_capacity(handles.len());
    for &handle in handles {
        let path = scene.loaded.path_of(handle).map(str::to_string);
        if path.as_deref() == Some(changed) {
            if let Some((text, data)) = fresh.take() {
                let text = Some(text);
                let edited = false;
                parts.push(Part {
                    path,
                    data,
                    text,
                    edited,
                });
                continue;
            }
        }
        let Some(document) = super::document::document(scene, handle) else {
            continue;
        };
        let name = path.as_deref().unwrap_or("Untitled");
        for line in &document.dropped {
            log::warn!(
                "[Scene] {name}: {line}: lost on {changed}'s reload, as no reference crosses \
                 scenes in a document"
            );
        }
        let mut data = document.data;
        crate::io::relative_scripts(&mut data);
        let text = path.as_deref().and_then(|p| scene.disk_text_at(p));
        let edited = path
            .as_deref()
            .is_none_or(|p| scene.edited_since_recorded(p));
        parts.push(Part {
            path,
            data,
            text,
            edited,
        });
    }
    parts
}

/// `changed` is a loaded scene's path, `text` and `data` what its file now holds.
pub fn reload_loaded(
    scene: &mut Scene,
    changed: &str,
    text: String,
    data: SceneData,
) -> Result<(), LoadError> {
    let handles = scene.loaded.handles();
    let active = scene.loaded.active();
    let active_at = handles.iter().position(|&h| h == active).unwrap_or(0);
    let parts = parts(scene, &handles, changed, (text, data));
    let edited: Vec<String> = parts
        .iter()
        .filter(|p| p.edited)
        .filter_map(|p| p.path.clone())
        .collect();
    let loaded = rebuild(scene, parts, active_at);
    for path in &edited {
        scene.keep_edited(path);
    }
    loaded
}

fn rebuild(scene: &mut Scene, parts: Vec<Part>, active_at: usize) -> Result<(), LoadError> {
    let mut parts = parts.into_iter();
    let Some(first) = parts.next() else {
        return Ok(());
    };
    let base = first.path.clone();
    let loaded = match &first.path {
        Some(path) => {
            let text = first.text.unwrap_or_default();
            crate::io::load_rehydrated(scene, path, text, RehydratedScene::new(first.data))
        }
        None => {
            crate::serialize::apply_scene_data(scene, first.data);
            Ok(())
        }
    };
    let mut joined = vec![0];
    for part in parts {
        let Some(path) = part.path else { continue };
        let document = RehydratedScene::new(part.data);
        let prepared = PreparedScene::new(path.clone(), document, SceneSidecars::read(&path));
        let (handle, _) = super::join_additive(scene, base.clone(), prepared);
        joined.push(handle);
        if let Some(text) = part.text {
            scene.record_disk_text_also(&path, text);
        }
    }
    if let Some(&handle) = joined.get(active_at) {
        // Which scene is active is not an edit: every mark stays as recorded above.
        scene.keeping_marks(|scene| scene.set_active_scene(handle));
    }
    loaded
}
