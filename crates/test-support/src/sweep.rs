//! Removes the temp folders of processes that no longer run, once per run.

use std::path::Path;

/// `<temp>/rusty-tests/<pid>/`, of every pid that is gone.
pub fn dead_processes() {
    // lint: allow(test-temp-dir) the sweep reads the per-pid root, the one place that keys it
    sweep(&std::env::temp_dir().join("rusty-tests"), gone);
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
}
