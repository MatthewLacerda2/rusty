//! A backup's writer half, off the frame: the comparison with the file, the text and the file.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use rusty_scene::{Scene, SceneData};

use super::{file_at, folder_name, settle, untitled_folder, Gather, Pending};

/// Per folder, the newest backup this process wrote: a match with the file settles no
/// further, so an earlier run's crash backup stays offered.
static THIS_RUNS_NEWEST: Mutex<BTreeMap<PathBuf, u64>> = Mutex::new(BTreeMap::new());

fn this_runs_newest(folder: &Path) -> Option<u64> {
    let newest = THIS_RUNS_NEWEST.lock().unwrap_or_else(|e| e.into_inner());
    newest.get(folder).copied()
}

fn note_written(folder: &Path, at: u64) {
    let mut newest = THIS_RUNS_NEWEST.lock().unwrap_or_else(|e| e.into_inner());
    let slot = newest.entry(folder.to_path_buf()).or_insert(at);
    *slot = (*slot).max(at);
}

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

/// `None`: the scene matches its file; its folder is settled up to this run's newest backup
/// there, so none holding edits since reverted is offered, and an earlier run's newer one is.
pub fn write_pending(dir: &Path, pending: Pending, now_ms: u64) -> Result<Option<PathBuf>, String> {
    let (scene, recorded) = (pending.scene.clone(), pending.recorded.clone());
    let mut data = pending.finish();
    if let (Some(scene), Some(recorded)) = (&scene, recorded) {
        if !crate::io::differs_from_text(&recorded, scene, &mut data) {
            let folder = dir.join(folder_name(scene));
            if let Some(newest) = this_runs_newest(&folder).filter(|_| folder.is_dir()) {
                settle(&folder, newest)?;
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
    note_written(&folder, at);
    Ok(path)
}
