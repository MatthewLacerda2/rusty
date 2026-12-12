//! A crash's record, appended to the frame log's open file by the crashing thread: the
//! writer thread copies the console once per frame, and a crash ends the process first.
//! An editor opened from the launcher has no stderr to read, so this file is where it is.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use serde_json::{json, Map};

use super::now_ms;
use super::record::line;

/// The file the writer is appending to, `None` between segments and once the log is closed.
static OPEN: Mutex<Option<PathBuf>> = Mutex::new(None);

pub(super) fn register() {
    rusty_logging::on_crash(append);
}

pub(super) fn opened(path: Option<PathBuf>) {
    *OPEN.lock().unwrap_or_else(PoisonError::into_inner) = path;
}

/// Never creates a file at a crash: with no segment open it does nothing.
fn append(text: &str) {
    let open = OPEN.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let Some(path) = open else {
        return;
    };
    // lint: allow(asset-write) the frame log's open segment, read by `Debug.FrameLog`, never by a path-keyed cache
    let Ok(mut file) = OpenOptions::new().append(true).open(path) else {
        return;
    };
    let mut body = Map::new();
    body.insert("msg".into(), json!(text));
    let record = line("crash", now_ms(), 0, &[], body);
    if writeln!(file, "{record}").is_ok() {
        let _ = file.sync_data();
    }
}

#[cfg(test)]
#[path = "crash_tests.rs"]
mod tests;
