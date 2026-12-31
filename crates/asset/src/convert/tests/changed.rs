//! The watch re-converts only what a change touched: a source it names, or
//! one whose conversion read a file it names; never every source.

use super::super::gate::{refresh_changed, touched};
use super::super::{cache_location, cached_gltf, record, Converted, Dependency};
use rusty_core::fs::written::Stale;
use std::path::{Path, PathBuf};

/// Two converted models, the first's stamp saying it read `library`.
fn converted() -> (PathBuf, PathBuf, PathBuf) {
    let dir = rusty_test_support::temp::dir();
    let fixture =
        rusty_core::project::checkout().join("tests/fixtures/models/embedded_textures.fbx");
    let [reads, plain] = ["reads.fbx", "plain.fbx"].map(|n| dir.join(n));
    for source in [&reads, &plain] {
        std::fs::copy(&fixture, source).unwrap();
        cached_gltf(source).unwrap();
    }
    let stamp_file = super::super::stamp_path(&cache_location(&reads).unwrap());
    let library = Dependency::look(&dir.join("library")).unwrap();
    let mut stamp = std::fs::read_to_string(&stamp_file).unwrap();
    let converted = Converted {
        depends_on: vec![library],
        ..Converted::default()
    };
    stamp.push_str(&record::record("", &converted));
    std::fs::write(stamp_file, stamp).unwrap();
    (dir, reads, plain)
}

fn noted(paths: &[&Path]) -> Stale {
    Stale::new(paths.iter().map(|p| p.to_string_lossy().into()).collect())
}

#[test]
fn a_noted_source_or_a_file_its_conversion_read_is_touched() {
    let (dir, reads, plain) = converted();
    let library = dir.join("library");
    assert_eq!(touched(&dir, &noted(&[&library])), vec![reads.clone()]);
    assert_eq!(touched(&dir, &noted(&[&plain])), vec![plain]);
    let elsewhere = dir.join("unrelated.png");
    assert!(touched(&dir, &noted(&[&elsewhere])).is_empty());
    assert!(touched(&dir, &noted(&[])).is_empty());
}

#[test]
fn a_failed_source_is_not_retried_when_something_else_changes() {
    let (dir, reads, plain) = converted();
    std::fs::write(&reads, "not an fbx").unwrap();
    assert!(touched(&dir, &noted(&[&reads])).contains(&reads));
    assert_eq!(refresh_changed(&dir, vec![]), 0);
    let other = vec![plain.to_string_lossy().into_owned()];
    assert!(!touched(&dir, &noted(&[&plain])).contains(&reads));
    assert_eq!(refresh_changed(&dir, other), 1);
}
