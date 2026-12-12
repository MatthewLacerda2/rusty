//! A backup folder is its scene's path with `%` and `/` escaped; a scene never saved
//! backs up into `untitled-<unix ms>`, one folder per process, stamped by its first
//! untitled backup, so a save of this process's untitled scene never ends the offer
//! of another run's.

use std::sync::OnceLock;

const UNTITLED: &str = "untitled-";

static THIS_RUN: OnceLock<u64> = OnceLock::new();

pub fn folder_name(scene: &str) -> String {
    let scene = scene.strip_prefix("./").unwrap_or(scene);
    scene.replace('%', "%25").replace('/', "%2F")
}

/// This process's untitled folder, stamped `now_ms` by its first call.
pub fn untitled_folder(now_ms: u64) -> String {
    format!("{UNTITLED}{}", THIS_RUN.get_or_init(|| now_ms))
}

/// `None` until this process wrote an untitled backup.
pub fn this_runs_untitled_folder() -> Option<String> {
    THIS_RUN.get().map(|at| format!("{UNTITLED}{at}"))
}

pub fn scene_of(folder: &str) -> Option<Option<String>> {
    if let Some(stamp) = folder.strip_prefix(UNTITLED) {
        let digits = !stamp.is_empty() && stamp.bytes().all(|b| b.is_ascii_digit());
        return digits.then_some(None);
    }
    let mut scene = String::new();
    let mut rest = folder;
    while let Some(at) = rest.find('%') {
        scene.push_str(&rest[..at]);
        let code = rest.get(at..at + 3)?;
        scene.push(match code {
            "%2F" => '/',
            "%25" => '%',
            _ => return None,
        });
        rest = &rest[at + 3..];
    }
    scene.push_str(rest);
    (!scene.is_empty()).then_some(Some(scene))
}
