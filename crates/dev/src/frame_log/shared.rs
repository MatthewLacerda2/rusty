//! A rolling log that several processes append to: each line is one write under a lock held
//! for that write alone, so a second process neither interleaves nor prunes under the first.
//! The frame log's one-writer `Segments` cannot serve it: its lock lasts the process.
//! Sharing `Segments`' file naming and listing is enough; its lock is not shared.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::Path;

use super::segments::{numbered_as, segment_path_as};

/// How a shared log names and bounds its files.
pub(crate) struct Spec {
    /// Files are `<prefix>-<n>.jsonl`.
    pub prefix: &'static str,
    /// Files kept: when the newest passes `per_file`, the oldest is deleted for a new one.
    pub files: usize,
    pub per_file: u64,
}

pub(crate) fn append(dir: &Path, spec: &Spec, line: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    // lint: allow(asset-write) a rolling log's lock file, never read as content
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join(format!(".{}.lock", spec.prefix)))?;
    lock.lock()?;
    let record = format!("{line}\n");
    let mut found = numbered_as(dir, spec.prefix);
    let newest = found.last().map(|(n, path)| {
        let bytes = std::fs::metadata(path).map_or(0, |m| m.len());
        (*n, bytes)
    });
    let n = match newest {
        Some((n, bytes)) if bytes == 0 || bytes + record.len() as u64 <= spec.per_file => n,
        Some((n, _)) => {
            while found.len() >= spec.files {
                let (_, oldest) = found.remove(0);
                let _ = std::fs::remove_file(oldest);
            }
            n + 1
        }
        None => 0,
    };
    // lint: allow(asset-write) a rolling log, read by `grep` and `jq`, never by a path-keyed cache
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(segment_path_as(dir, spec.prefix, n))?;
    file.write_all(record.as_bytes())
}

#[cfg(test)]
#[path = "shared_tests.rs"]
mod tests;
