//! stored-format: `cache/scene-backups/<scene>/<unix ms>.scene`, a scene's backups
//! Unity's `Temp/__Backupscenes`, kept as a history; the caller passes the clock.

mod folder;

use std::path::{Path, PathBuf};

use rusty_scene::{Scene, SceneData};

pub use folder::{folder_name, scene_of};

pub const DIR: &str = "cache/scene-backups";
pub const KEEP: usize = 10;
pub const MAX_AGE_MS: u64 = 2 * 24 * 60 * 60 * 1000;
const EXTENSION: &str = "scene";
const SETTLED: &str = "settled";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub scene: Option<String>,
    pub backup: PathBuf,
}

impl Offer {
    pub fn warning(&self) -> String {
        let backup = self.backup.display();
        match &self.scene {
            Some(scene) => format!(
                "'{scene}' has a backup newer than its last save: {backup}. Restore \
                 it with Scene.Load(Editor.RestoreBackup(\"{backup}\")), or turn it down \
                 with Editor.DismissBackup(\"{backup}\")"
            ),
            None => format!(
                "a scene never saved has a backup: {backup}. Open it with \
                 Scene.Load(\"{backup}\"), then Scene.Save(path), or turn it down with \
                 Editor.DismissBackup(\"{backup}\")"
            ),
        }
    }
}

pub fn write_unsaved(
    dir: &Path,
    scene: &Scene,
    current: Option<&str>,
    now_ms: u64,
) -> Result<Vec<PathBuf>, String> {
    let documents = crate::scenes::unsaved_documents(scene, current, true);
    let written = documents
        .iter()
        .map(|(path, data)| write_data(dir, path.as_deref(), data, now_ms));
    written.collect()
}

/// The serializing half, which a caller may run off its frame (the document is plain data).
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
    let folder = dir.join(folder_name(scene));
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

fn file_at(folder: &Path, ms: u64) -> PathBuf {
    folder.join(format!("{ms:013}.{EXTENSION}"))
}

/// Newest first.
fn backups_in(folder: &Path) -> Vec<(u64, PathBuf)> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut found: Vec<(u64, PathBuf)> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let stem = path.file_stem()?.to_str()?;
            let ours = path.extension().is_some_and(|e| e == EXTENSION);
            Some((stem.parse().ok().filter(|_| ours)?, path))
        })
        .collect();
    found.sort_unstable_by_key(|(at, _)| std::cmp::Reverse(*at));
    found
}

fn folders(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    found.sort_unstable();
    found
}

pub fn prune(dir: &Path, now_ms: u64) -> Vec<PathBuf> {
    let mut deleted = Vec::new();
    for folder in folders(dir) {
        for (at, path) in backups_in(&folder).into_iter().skip(KEEP) {
            if now_ms.saturating_sub(at) > MAX_AGE_MS && std::fs::remove_file(&path).is_ok() {
                deleted.push(path);
            }
        }
    }
    deleted
}

pub fn offers(dir: &Path) -> Vec<Offer> {
    let mut found = Vec::new();
    for folder in folders(dir) {
        let Some(scene) = folder
            .file_name()
            .and_then(|n| n.to_str())
            .and_then(scene_of)
        else {
            continue;
        };
        let Some((taken, backup)) = backups_in(&folder).into_iter().next() else {
            continue;
        };
        let settled = settled_at(&folder).is_some_and(|settled| taken <= settled);
        if !settled && newer_than_its_scene(taken, scene.as_deref()) {
            found.push(Offer { scene, backup });
        }
    }
    found
}

/// `taken`, from the file name, precedes the writer's finish: a save during the write is newer.
fn newer_than_its_scene(taken: u64, scene: Option<&str>) -> bool {
    match scene.and_then(|scene| modified_ms(Path::new(scene))) {
        Some(saved) => taken > saved,
        None => true,
    }
}

fn modified_ms(path: &Path) -> Option<u64> {
    let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok()?;
    let since = modified.duration_since(std::time::UNIX_EPOCH).ok()?;
    u64::try_from(since.as_millis()).ok()
}

/// No backup taken at or before this unix ms is offered.
fn settled_at(folder: &Path) -> Option<u64> {
    let text = std::fs::read_to_string(folder.join(SETTLED)).ok()?;
    text.trim().parse().ok()
}

fn settle(folder: &Path, at: u64) -> Result<(), String> {
    if settled_at(folder).is_some_and(|settled| settled >= at) {
        return Ok(());
    }
    let path = folder.join(SETTLED);
    // lint: allow(asset-write) a backup folder's note, never read by a path-keyed cache
    rusty_core::fs::write_atomic(&path, at.to_string().as_bytes())
        .map_err(|e| format!("{}: {e}", path.display()))
}

pub fn announce(dir: &Path) -> Vec<Offer> {
    let found = offers(dir);
    for offer in &found {
        log::warn!("[Backup] {}", offer.warning());
    }
    found
}

/// And every older one; a newer one is offered again.
pub fn dismiss(backup: &Path) -> Result<(), String> {
    let (folder, taken) = located(backup)?;
    if !backup.is_file() {
        return Err(format!("{} is no backup file", backup.display()));
    }
    settle(folder, taken)
}

/// A Save As out of `before` (`None`: untitled) ends the offer of its backups.
pub fn settle_after_save(dir: &Path, before: Option<&str>, saved: &str) {
    if before.is_some_and(|before| before == saved) {
        return;
    }
    let folder = dir.join(folder_name(before));
    let Some(at) = modified_ms(Path::new(saved)).filter(|_| folder.is_dir()) else {
        return;
    };
    if let Err(err) = settle(&folder, at) {
        log::warn!("[Backup] could not note the save of {saved}: {err}");
    }
}

fn located(backup: &Path) -> Result<(&Path, u64), String> {
    let outside = || {
        format!(
            "{} is not a backup in a scene backup folder ({DIR}/<scene>/<unix ms>.{EXTENSION})",
            backup.display()
        )
    };
    let folder = backup.parent().ok_or_else(outside)?;
    let named = folder.file_name().and_then(|n| n.to_str());
    named.and_then(scene_of).ok_or_else(outside)?;
    let ours = backup.extension().is_some_and(|e| e == EXTENSION);
    let stem = backup.file_stem().and_then(|s| s.to_str()).filter(|_| ours);
    let taken = stem.and_then(|s| s.parse().ok()).ok_or_else(outside)?;
    Ok((folder, taken))
}

/// Into the scene's file, so a load reads the scene's own sidecars, which a backup lacks.
pub fn restore(backup: &Path) -> Result<String, String> {
    let named = backup
        .parent()
        .and_then(|f| f.file_name())
        .and_then(|n| n.to_str());
    let scene = named.and_then(scene_of).ok_or_else(|| {
        format!(
            "{} is not in a scene backup folder ({DIR}/<scene>/)",
            backup.display()
        )
    })?;
    let scene = scene.ok_or(
        "a scene never saved has no file to restore into: Scene.Load the backup, then \
         Scene.Save(path)",
    )?;
    let shown = backup.to_string_lossy();
    let text = rusty_scene::io::read_text(&shown)?;
    rusty_scene::parse_scene_text(&text, &shown)?;
    // lint: allow(asset-write) a scene document, read whole on load
    rusty_core::fs::write_atomic(Path::new(&scene), text.as_bytes())
        .map_err(|e| format!("Failed to write scene file {scene}: {e}"))?;
    Ok(scene)
}

#[cfg(test)]
#[path = "settle_tests.rs"]
mod settle_tests;
#[cfg(test)]
mod tests;
