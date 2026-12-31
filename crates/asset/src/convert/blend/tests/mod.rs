//! The `.blend` fixture through Blender. These need Blender 5+, so they
//! are skipped by default and run by CI's `blender` job (`--run-ignored only`).
//! Finding Blender is tested without it, with fakes (`locate`).

use crate::convert::{converter_for, refresh};
use crate::gltf::import::import_from;
use crate::ImportedAsset;
use std::path::{Path, PathBuf};

mod fingerprint;
mod known;
mod linked;
mod locate;
mod painted;
mod run;

pub(super) fn fixture(name: &str) -> PathBuf {
    rusty_core::project::checkout()
        .join("tests/fixtures/models")
        .join(name)
}

/// `textured.blend` converted fresh into `out`, then imported as an import would.
fn import(out: &Path) -> ImportedAsset {
    let source = fixture("textured.blend");
    let converter = converter_for(&source).expect("a .blend converts");
    refresh(converter, &source, out).expect("the fixture converts");
    import_from(out, Some(&source.to_string_lossy())).expect("its glTF imports")
}

#[test]
// lint: allow(skip) needs Blender 5+; CI's `blender` job installs it and runs this
#[ignore]
fn a_blend_imports_to_a_gltf_with_its_meshes() {
    let asset = import(&rusty_test_support::temp::dir().join("textured.blend.glb"));
    let mut meshes = asset.sub_mesh_ids();
    meshes.sort();
    assert_eq!(meshes, ["Cube", "Plane"]);
    let cube = asset.sub_meshes.iter().find(|m| m.id == "Cube").unwrap();
    assert_eq!(cube.indices.len(), 36, "twelve triangles");
}

#[test]
// lint: allow(skip) needs Blender 5+; CI's `blender` job installs it and runs this
#[ignore]
fn a_blend_keeps_its_materials_names_and_no_image() {
    let out = rusty_test_support::temp::dir().join("textured.blend.glb");
    let asset = import(&out);
    let names: Vec<&str> = asset.materials.iter().map(|m| m.name.as_str()).collect();
    for name in ["Packed", "External"] {
        assert!(names.contains(&name), "{names:?}");
    }
    let doc = gltf::Gltf::open(&out).expect("the cached .glb reads");
    assert_eq!(doc.images().count(), 0);
    let stamp = std::fs::read_to_string(super::super::record::stamp_path(&out)).unwrap();
    assert!(!stamp.contains("textured_bricks.png"), "{stamp}");
    let tool = super::identify().expect("a Blender");
    assert!(
        stamp.lines().next().unwrap().ends_with(&format!(" {tool}")),
        "{stamp}"
    );
}
