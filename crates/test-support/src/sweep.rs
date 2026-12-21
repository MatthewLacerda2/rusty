//! Removes stale temp folders and old converter work files, once per process.

use std::path::Path;
use std::time::Duration;

const IMPORT_MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);

/// `<temp>/rusty-tests/<pid>/`, of every pid that is gone.
pub fn dead_processes() {
    // lint: allow(test-temp-dir) the sweep reads the per-pid root, the one place that keys it
    sweep(&std::env::temp_dir().join("rusty-tests"), gone);
}

/// `rusty-import`'s files older than [`IMPORT_MAX_AGE`].
pub fn stale_imports() {
    sweep_stale(&std::env::temp_dir().join("rusty-import"));
}

/// Reads the folder's own entries; a symlink among them is never followed.
fn sweep_stale(root: &Path) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let Ok(modified) = meta.modified() else {
            continue;
        };
        // lint: allow(statement-opt-out) the file's age: the one clock read the operator allowed
        #[expect(
            clippy::disallowed_methods,
            reason = "a file's age is read against the wall clock, once per process, to bound the import folder"
        )]
        let age = modified.elapsed().ok();
        if is_stale(age) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

/// `None` is a future date: kept.
fn is_stale(age: Option<Duration>) -> bool {
    age.is_some_and(|age| age > IMPORT_MAX_AGE)
}

/// Removes the folder of every pid `gone` reports as no longer running.
fn sweep(root: &Path, gone: impl Fn(u32) -> bool) {
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|s| s.parse().ok()) else {
            continue;
        };
        if gone(pid) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

/// Only a pid known to be gone counts: off Linux nothing is, so nothing is swept.
fn gone(pid: u32) -> bool {
    cfg!(target_os = "linux") && !Path::new("/proc").join(pid.to_string()).exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_gone_pids_folder_is_swept_and_a_live_one_is_kept() {
        let root = crate::temp::dir().join("sweep");
        let (dead, live) = (root.join("4000000000"), root.join("4000000001"));
        std::fs::create_dir_all(dead.join("t")).unwrap();
        std::fs::create_dir_all(live.join("t")).unwrap();
        sweep(&root, |pid| pid == 4_000_000_000);
        assert!(!dead.exists(), "a gone pid's folder survived the sweep");
        assert!(live.join("t").is_dir(), "a live pid's folder was swept");
    }

    #[test]
    fn the_running_process_is_never_gone() {
        assert!(!gone(std::process::id()), "the running pid read as gone");
    }

    #[test]
    fn dead_processes_keeps_the_running_process_folder() {
        let mine = std::env::temp_dir()
            .join("rusty-tests")
            .join(std::process::id().to_string());
        let marker = mine.join("sweep-keeps-mine").join("t");
        std::fs::create_dir_all(&marker).unwrap();
        dead_processes();
        assert!(
            marker.is_dir(),
            "dead_processes swept the running pid's folder"
        );
        let _ = std::fs::remove_dir_all(mine.join("sweep-keeps-mine"));
    }

    #[test]
    fn the_age_rule_takes_only_a_file_past_the_bound() {
        let day = Duration::from_secs(24 * 60 * 60);
        assert!(is_stale(Some(day + Duration::from_secs(1))));
        assert!(
            !is_stale(Some(day)),
            "a file exactly at the bound was swept"
        );
        assert!(!is_stale(Some(Duration::from_secs(60 * 60))));
        assert!(!is_stale(None), "a file dated in the future was swept");
    }

    /// Dates `path` `shift` seconds from its write time, earlier when positive.
    fn dated(path: &Path, shift: i64) {
        std::fs::write(path, "work").unwrap();
        let file = std::fs::File::options().write(true).open(path).unwrap();
        let written = file.metadata().unwrap().modified().unwrap();
        let when = if shift >= 0 {
            written - Duration::from_secs(shift as u64)
        } else {
            written + Duration::from_secs(shift.unsigned_abs())
        };
        file.set_modified(when).unwrap();
    }

    const DAY: i64 = 24 * 60 * 60;

    #[test]
    fn a_file_past_the_age_bound_goes_and_a_younger_or_future_one_stays() {
        let root = crate::temp::dir().join("imports");
        std::fs::create_dir_all(&root).unwrap();
        let (old, young, future) = (
            root.join("old.bctex"),
            root.join("young.bctex"),
            root.join("future.bctex"),
        );
        dated(&old, 2 * DAY);
        dated(&young, 60 * 60);
        dated(&future, -60 * 60);
        sweep_stale(&root);
        assert!(
            !old.exists(),
            "a file past the age bound survived the sweep"
        );
        assert!(young.exists(), "a file inside the age bound was swept");
        assert!(future.exists(), "a file dated in the future was swept");
    }

    #[test]
    fn a_subfolder_and_a_symlink_out_of_the_folder_are_not_touched() {
        let base = crate::temp::dir().join("imports-shape");
        let root = base.join("rusty-import");
        std::fs::create_dir_all(root.join("import-locks")).unwrap();
        let lock = root.join("import-locks").join("a.lock");
        dated(&lock, 2 * DAY);
        let target = base.join("target.bin");
        dated(&target, 2 * DAY);
        #[cfg(target_os = "linux")]
        std::os::unix::fs::symlink(&target, root.join("link.bctex")).unwrap();
        sweep_stale(&root);
        assert!(lock.exists(), "a subfolder's file was swept");
        assert!(target.exists(), "a link's target was swept");
        #[cfg(target_os = "linux")]
        assert!(
            root.join("link.bctex").symlink_metadata().is_ok(),
            "the link was removed"
        );
    }

    #[test]
    fn a_missing_folder_is_no_error() {
        let root = crate::temp::dir().join("imports-missing");
        sweep_stale(&root);
    }
}
