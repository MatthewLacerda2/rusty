mod load;
mod query;
mod stand_ins;

use std::path::{Path, PathBuf};

use glam::Vec3;
use rusty_test_support::temp;

use super::{Piece, WorldManifest};

pub(super) fn piece(scene: &str, min: Vec3, max: Vec3) -> Piece {
    Piece {
        scene: scene.into(),
        min,
        max,
        stand_in: None,
    }
}

pub(super) fn manifest(pieces: Vec<Piece>) -> WorldManifest {
    WorldManifest {
        base: "base.scene".into(),
        cell: Vec3::splat(100.0),
        pieces,
    }
}

/// A project folder holding every named file, and the manifest written beside them.
pub(super) fn project(m: &WorldManifest, files: &[&str]) -> PathBuf {
    let root = temp::dir();
    std::fs::create_dir_all(root.join("world")).expect("world folder");
    for f in files.iter().chain(&["base.scene"]) {
        std::fs::write(root.join("world").join(f), "{}").expect("piece file");
    }
    std::fs::write(root.join("world/a.world.json"), m.to_json().expect("json")).expect("manifest");
    root
}

pub(super) fn refusal(root: &Path) -> String {
    WorldManifest::load(root, "world/a.world.json").expect_err("refused")
}

pub(super) const FLAT: (Vec3, Vec3) = (Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 10.0, 10.0));
