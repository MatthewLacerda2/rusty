//! The import folder's age sweep, through the public door. `temp::dir()` runs the
//! sweep at a process's first claim, so this file holds this one test only: nothing
//! else in its process claims first.

use std::fs::File;
use std::path::Path;
use std::time::Duration;

use rusty_test_support::temp;

const TWO_DAYS: Duration = Duration::from_secs(2 * 24 * 60 * 60);

/// Writes `path`, then dates it `earlier` before its own write time.
fn dated_back(path: &Path, earlier: Duration) {
    std::fs::write(path, "work").unwrap();
    let file = File::options().write(true).open(path).unwrap();
    let written = file.metadata().unwrap().modified().unwrap();
    file.set_modified(written - earlier).unwrap();
}

#[test]
fn temp_dir_sweeps_an_import_file_past_the_bound_and_keeps_a_young_one() {
    let pid = std::process::id();
    let import = std::env::temp_dir().join("rusty-import");
    std::fs::create_dir_all(&import).unwrap();
    let old = import.join(format!("old-{pid}.bctex"));
    let young = import.join(format!("young-{pid}.bctex"));
    dated_back(&old, TWO_DAYS);
    std::fs::write(&young, "work").unwrap();

    let dir = temp::dir();
    let (old_gone, young_kept) = (!old.exists(), young.exists());
    let _ = std::fs::remove_file(&young);

    assert!(old_gone, "an import file two days old survived temp::dir()");
    assert!(young_kept, "a fresh import file was swept by temp::dir()");
    let per_pid = std::env::temp_dir()
        .join("rusty-tests")
        .join(pid.to_string());
    assert!(
        dir.starts_with(&per_pid) && dir.is_dir(),
        "temp::dir() gave {} instead of a folder under {}",
        dir.display(),
        per_pid.display()
    );
}
