//! stored-format: a piece's stand-in (`<piece>.scene.hlod`), listed by the world manifest
//!
//! One piece's static meshes merged into one simplified mesh with one atlas: what is
//! drawn while the piece itself is far or unloaded (one level of Unreal's HLOD).

mod atlas;
mod file;

use std::path::Path;

use glam::{Vec2, Vec3};

pub use atlas::Atlas;

pub const SUFFIX: &str = ".hlod";

/// `foo.scene` → `foo.scene.hlod`: a path on disk, or the manifest's own spelling.
pub fn stand_in_path(piece_scene: &str) -> String {
    format!("{piece_scene}{SUFFIX}")
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StandInVertex {
    /// World space, unshifted, as the manifest's boxes are.
    pub position: Vec3,
    pub normal: Vec3,
    /// Into the atlas, each axis in 0..=1.
    pub uv: Vec2,
}

/// Whole by construction: [`StandIn::new`] is the one way to make one, a read file included.
#[derive(Clone, Debug, PartialEq)]
pub struct StandIn {
    vertices: Vec<StandInVertex>,
    indices: Vec<u32>,
    atlas: Atlas,
}

impl StandIn {
    pub fn new(
        vertices: Vec<StandInVertex>,
        indices: Vec<u32>,
        atlas: Atlas,
    ) -> Result<Self, String> {
        check_mesh(&vertices, &indices)?;
        atlas.check()?;
        Ok(Self {
            vertices,
            indices,
            atlas,
        })
    }

    pub fn vertices(&self) -> &[StandInVertex] {
        &self.vertices
    }

    pub fn indices(&self) -> &[u32] {
        &self.indices
    }

    pub fn atlas(&self) -> &Atlas {
        &self.atlas
    }

    pub fn triangles(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        let empty = (Vec3::INFINITY, Vec3::NEG_INFINITY);
        self.vertices.iter().fold(empty, |(min, max), v| {
            (min.min(v.position), max.max(v.position))
        })
    }

    pub fn save(&self, path: &Path) -> Result<(), String> {
        // lint: allow(asset-write) a stand-in, read whole by the streamer alone
        rusty_core::fs::write_atomic(path, &file::encode(self))
            .map_err(|e| format!("stand-in {}: {e}", path.display()))
    }

    pub fn load(path: &Path) -> Result<Self, String> {
        std::fs::read(path)
            .map_err(|e| e.to_string())
            .and_then(|bytes| file::decode(&bytes))
            .map_err(|e| format!("stand-in {}: {e}", path.display()))
    }
}

fn check_mesh(vertices: &[StandInVertex], indices: &[u32]) -> Result<(), String> {
    if indices.is_empty() || !indices.len().is_multiple_of(3) {
        return Err(format!(
            "{} indices are not one or more whole triangles",
            indices.len()
        ));
    }
    let count = vertices.len();
    if let Some(i) = indices.iter().find(|&&i| i as usize >= count) {
        return Err(format!("index {i} names one of {count} vertices"));
    }
    for (i, v) in vertices.iter().enumerate() {
        if !(v.position.is_finite() && v.normal.is_finite()) {
            return Err(format!("vertex {i} has a NaN or infinite value"));
        }
        // A NaN is in no range.
        if !v.uv.to_array().iter().all(|c| (0.0..=1.0).contains(c)) {
            return Err(format!("vertex {i}'s uv {} is outside the atlas", v.uv));
        }
    }
    Ok(())
}

#[cfg(test)]
mod atlas_tests;
#[cfg(test)]
mod tests;
