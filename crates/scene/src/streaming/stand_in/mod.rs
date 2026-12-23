//! stored-format: a piece's stand-in (`<piece>.scene.hlod`), its merged mesh and its atlas
//!
//! What is drawn of a piece while its objects are not loaded: one mesh, unlit, its atlas the
//! final colour with the baked light in it.

mod file;

use std::path::PathBuf;

use glam::{Vec2, Vec3};
use rusty_asset::lightmap_page::{self, Page, PageFormat};

pub use file::VERSION;

const SUFFIX: &str = ".hlod";
/// wgpu's default 2D texture limit, which every device has.
const MAX_EDGE: u32 = 8192;
/// wgpu's default buffer limit.
const MAX_BUFFER: usize = 256 << 20;
const MAX_VERTICES: usize = MAX_BUFFER / file::VERTEX_BYTES;
const MAX_INDICES: usize = MAX_BUFFER / file::INDEX_BYTES;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StandInVertex {
    /// World space, unshifted, as the piece's box is.
    pub position: Vec3,
    pub normal: Vec3,
    /// Into the atlas, 0 to 1.
    pub uv: Vec2,
}

/// Only [`StandIn::new`] makes one, so what it checks always holds.
#[derive(Clone, Debug, PartialEq)]
pub struct StandIn {
    vertices: Vec<StandInVertex>,
    indices: Vec<u32>,
    atlas: Page,
}

impl StandIn {
    pub fn new(
        vertices: Vec<StandInVertex>,
        indices: Vec<u32>,
        atlas: Page,
    ) -> Result<Self, String> {
        check_counts(vertices.len(), indices.len())?;
        for (i, v) in vertices.iter().enumerate() {
            if !(v.position.is_finite() && v.normal.is_finite()) {
                return Err(format!("vertex {i} has a position or normal not finite"));
            }
            if !(0.0..=1.0).contains(&v.uv.x) || !(0.0..=1.0).contains(&v.uv.y) {
                return Err(format!("vertex {i} has its uv {} outside the atlas", v.uv));
            }
        }
        if let Some(index) = indices.iter().find(|&&i| i as usize >= vertices.len()) {
            return Err(format!("index {index} is past {} vertices", vertices.len()));
        }
        check_atlas(&atlas)?;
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

    pub fn atlas(&self) -> &Page {
        &self.atlas
    }
}

pub fn stand_in_path(piece_scene: &str) -> PathBuf {
    PathBuf::from(format!("{piece_scene}{SUFFIX}"))
}

fn check_counts(vertices: usize, indices: usize) -> Result<(), String> {
    if vertices > MAX_VERTICES || indices > MAX_INDICES {
        return Err(format!(
            "{vertices} vertices and {indices} indices, over the {MAX_VERTICES} and \
             {MAX_INDICES} a GPU buffer holds"
        ));
    }
    if indices == 0 || !indices.is_multiple_of(3) {
        return Err(format!("{indices} indices are not whole triangles"));
    }
    Ok(())
}

fn check_atlas(atlas: &Page) -> Result<(), String> {
    if atlas.format != PageFormat::Bc6h {
        return Err(format!("a {:?} atlas, not BC6H", atlas.format));
    }
    check_shape(atlas.edge, atlas.levels.len())?;
    for (l, level) in atlas.levels.iter().enumerate() {
        let want = atlas.format.level_len(atlas.edge >> l);
        if level.len() != want {
            let has = level.len();
            return Err(format!("atlas level {l} holds {has} bytes, not {want}"));
        }
    }
    Ok(())
}

fn check_shape(edge: u32, levels: usize) -> Result<(), String> {
    if edge == 0 || edge > MAX_EDGE || !edge.is_multiple_of(4) {
        return Err(format!(
            "an atlas {edge} texels wide, not a multiple of 4 up to {MAX_EDGE}"
        ));
    }
    if levels == 0 || levels > lightmap_page::max_levels(edge) as usize {
        return Err(format!("{levels} levels for a {edge}² atlas"));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
