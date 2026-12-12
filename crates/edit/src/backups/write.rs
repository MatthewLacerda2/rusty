//! A backup's writer half, off the frame: the comparison with the file, the text and the file.

use std::path::{Path, PathBuf};

use rusty_scene::{Scene, SceneData};

use super::{file_at, folder_name, settle, untitled_folder, Gather, Pending};

pub fn write_unsaved(
    dir: &Path,
    scene: &Scene,
    current: Option<&str>,
    now_ms: u64,
) -> Result<Vec<PathBuf>, String> {
    let pending = Gather::default().unsaved(scene, current);
    let written = pending
        .into_iter()
        .map(|pending| write_pending(dir, pending, now_ms));
    written.filter_map(Result::transpose).collect()
}

/// `None`: the scene matches its file; its folder is settled at `now_ms`, so no older backup
/// holding edits since undone is offered.
pub fn write_pending(dir: &Path, pending: Pending, now_ms: u64) -> Result<Option<PathBuf>, String> {
    let (scene, recorded) = (pending.scene.clone(), pending.recorded.clone());
    let mut data = pending.finish();
    if let (Some(scene), Some(recorded)) = (&scene, recorded) {
        if !crate::io::differs_from_text(&recorded, scene, &mut data) {
            let folder = dir.join(folder_name(scene));
            if folder.is_dir() {
                settle(&folder, now_ms)?;
            }
            return Ok(None);
        }
    }
    write_data(dir, scene.as_deref(), &data, now_ms).map(Some)
}

pub fn write_data(
    dir: &Path,
    scene: Option<&str>,
    data: &SceneData,
    now_ms: u64,
) -> Result<PathBuf, String> {
    let text = serde_json::to_string_pretty(data)
        .map_err(|e| format!("Failed to serialize scene: {e}"))?;
    write(dir, scene, &text, now_ms)
}

pub fn write(dir: &Path, scene: Option<&str>, text: &str, now_ms: u64) -> Result<PathBuf, String> {
    let folder = dir.join(match scene {
        Some(scene) => folder_name(scene),
        None => untitled_folder(now_ms),
    });
    std::fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let mut at = now_ms;
    let mut path = file_at(&folder, at);
    while path.exists() {
        at += 1;
        path = file_at(&folder, at);
    }
    // lint: allow(asset-write) a backup, never read by a path-keyed cache
    rusty_core::fs::write_atomic(&path, text.as_bytes())
        .map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}
