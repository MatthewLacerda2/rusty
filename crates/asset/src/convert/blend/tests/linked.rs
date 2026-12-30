//! A linked library is a dependency of the conversion. Needs Blender 5+, so skipped by
//! default (see `tests`).

use super::fixture;
use crate::convert::{converter_for, refresh};

#[test]
// lint: allow(skip) needs Blender 5+; CI's `blender` job installs it and runs this
#[ignore]
fn a_linked_library_is_a_dependency() {
    let source = fixture("linked.blend");
    let out = rusty_test_support::temp::dir().join("linked.blend.glb");
    refresh(converter_for(&source).unwrap(), &source, &out).expect("converts");
    let stamp = std::fs::read_to_string(super::super::super::record::stamp_path(&out)).unwrap();
    assert!(stamp.contains("linked_lib.blend"), "{stamp}");
}
