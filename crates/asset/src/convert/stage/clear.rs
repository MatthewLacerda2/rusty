use super::STAGING;
use rusty_core::fs;
use std::path::{Path, PathBuf};

/// What a crashed swap left behind.
pub(super) fn clear(dir: &Path, name: &str) {
    let staging_of = format!(".{name}");
    let stamp_of = format!("{name}.source");
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let entry_name = entry.file_name().to_string_lossy().into_owned();
        if fs::is_unique_sibling(&entry_name, &staging_of, STAGING) {
            let _ = std::fs::remove_dir_all(entry.path());
        } else if fs::is_unique_sibling(&entry_name, &stamp_of, fs::TEMP_SUFFIX) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// `out`'s folder (`.` for a bare file name) and file name. The lossy read loses nothing: a
/// cache path is UTF-8, as `project_relative` refuses any other and `temp_path` builds one.
pub(super) fn split(out: &Path) -> (PathBuf, String) {
    let dir = match out.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.to_path_buf(),
        _ => PathBuf::from("."),
    };
    let name = out
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    (dir, name)
}
