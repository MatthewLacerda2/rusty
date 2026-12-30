//! A conversion notes what it swapped in, in the write log: the cached
//! `.glb` and the source, so a path-keyed cache drops what it read from the old
//! conversion.

use super::super::refresh;
use super::COPY;
use rusty_core::fs::written::written_since;
use std::path::Path;

/// The paths noted while `refresh` re-made `out` from `source`.
fn noted_by_refresh(source: &Path, out: &Path) -> Vec<String> {
    let (start, _) = written_since(u64::MAX);
    refresh(&COPY, source, out).unwrap();
    written_since(start).1
}

#[test]
fn a_conversion_notes_the_glb_and_the_source_never_a_staged_file() {
    let dir = rusty_test_support::temp::dir();
    let (source, out) = (dir.join("a.src"), dir.join("cache").join("a.src.glb"));
    std::fs::write(&source, "one").unwrap();
    for _ in 0..2 {
        // Only this test's paths: other tests write the same process-wide log.
        let noted: Vec<String> = noted_by_refresh(&source, &out)
            .into_iter()
            .filter(|p| Path::new(p).starts_with(&dir))
            .collect();
        for path in [out.to_string_lossy(), source.to_string_lossy()] {
            assert!(noted.contains(&path.into_owned()), "{noted:?}");
        }
        assert_eq!(noted.len(), 2, "{noted:?}");
        std::fs::write(&source, "two").unwrap();
    }
}

#[test]
fn a_current_cache_notes_nothing() {
    let dir = rusty_test_support::temp::dir();
    let (source, out) = (dir.join("b.src"), dir.join("cache").join("b.src.glb"));
    std::fs::write(&source, "one").unwrap();
    refresh(&COPY, &source, &out).unwrap();
    let noted = noted_by_refresh(&source, &out);
    assert!(
        !noted.contains(&out.to_string_lossy().into_owned()),
        "{noted:?}"
    );
}
