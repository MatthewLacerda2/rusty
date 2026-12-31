use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::sync::Mutex;

use super::encode::Cores;
use super::refresh::{files, refresh_on};
use crate::convert;
use crate::sidecar;
use rusty_core::fs::written::Stale;

/// Only the files the watch sees.
pub fn queue_changed(root: &Path, changed: &Stale) {
    if changed.is_empty() {
        return;
    }
    let names = |path: &Path| changed.matches(&path.to_string_lossy());
    let touched = files(root)
        .into_iter()
        .filter(|image| names(image) || names(&sidecar::meta_path(image)));
    queue(touched.collect());
}

static WORKER: Mutex<Option<Sender<PathBuf>>> = Mutex::new(None);

/// Nothing is queued while imports are refused (Play); a change seen then is queued after Stop.
pub fn queue(sources: Vec<PathBuf>) {
    if sources.is_empty() || !convert::conversion_allowed() {
        return;
    }
    let mut worker = WORKER.lock().unwrap_or_else(|e| e.into_inner());
    let inbox = worker.get_or_insert_with(start);
    for source in sources {
        if inbox.send(source).is_err() {
            // The worker panicked: the next queue starts another.
            log::warn!("[Import] the texture import worker stopped; textures stay uncompressed");
            *worker = None;
            return;
        }
    }
}

pub(super) fn import_queued(source: &Path) {
    // Gone since queued. The match below covers a later removal.
    if !source.exists() {
        return;
    }
    match refresh_on(source, "", Cores::Half) {
        Ok(true) => {
            let path = source.to_string_lossy();
            rusty_core::fs::written::note_written(&path);
            log::info!("[Import] compressed {path}");
        }
        Ok(false) => {}
        Err(_) if !source.exists() => {}
        Err(e) => {
            log::warn!("[Import] {e}");
            // The console shows it only on a drawn frame.
            rusty_core::wake::frame();
        }
    }
}

fn start() -> Sender<PathBuf> {
    let (inbox, sent) = channel::<PathBuf>();
    let spawned = std::thread::Builder::new()
        .name("texture-import".into())
        .spawn(move || {
            for source in sent {
                import_queued(&source);
            }
        });
    if let Err(e) = spawned {
        log::warn!("[Import] could not start the texture import worker: {e}");
    }
    inbox
}
