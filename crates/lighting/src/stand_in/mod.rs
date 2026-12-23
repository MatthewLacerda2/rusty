//! A streamed piece's stand-in (`rusty_scene::streaming::stand_in`). Its budget buys
//! a city block a few boxes, where a mesh simplifier leaves spikes: only a large connected part
//! is simplified, the others are boxed together. The bounds stay the piece's.

mod atlas;
mod merge;
mod parts;
mod source;
mod surface;

use glam::{Vec2, Vec3};

use rusty_asset::lightmap_uv::{unwrap, LightmapUvSettings, REFERENCE_TEXELS_PER_UNIT};
use rusty_components::mesh::area_weighted_normals;
use rusty_core::collections::Map;
use rusty_scene::lighting::settings::page_edge;
use rusty_scene::streaming::stand_in::StandInVertex;

use crate::lightmap::BakeScene;

pub use atlas::atlas;

/// One box.
pub const MIN_TRIANGLES: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StandInSettings {
    pub triangle_share: f32,
    /// In texels, before [`edge`](Self::edge).
    pub atlas_edge: u32,
}

impl Default for StandInSettings {
    fn default() -> Self {
        Self {
            triangle_share: 0.02,
            atlas_edge: 256,
        }
    }
}

impl StandInSettings {
    /// A power of two a page can have.
    pub fn edge(&self) -> u32 {
        page_edge(self.atlas_edge)
    }

    pub fn budget(&self, triangles: usize) -> usize {
        let share = match self.triangle_share.is_nan() {
            true => Self::default().triangle_share,
            false => self.triangle_share.clamp(0.0, 1.0),
        };
        ((triangles as f32 * share) as usize).max(MIN_TRIANGLES)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Geometry {
    pub vertices: Vec<StandInVertex>,
    pub indices: Vec<u32>,
}

#[derive(Clone, Debug, Default)]
struct Soup {
    positions: Vec<[f32; 3]>,
    indices: Vec<u32>,
}

/// `None` for a piece that shows no static mesh. `piece` is read from
/// [`UnreadScene::for_probes`](crate::lightmap::UnreadScene::for_probes): one level a LOD Group.
pub fn geometry(piece: &BakeScene, settings: &StandInSettings) -> Option<Geometry> {
    let soup = merged(piece);
    let count = soup.indices.len() / 3;
    if count == 0 {
        return None;
    }
    let budget = settings.budget(count);
    let small = match count <= budget {
        true => soup,
        false => {
            let parts = parts::of(&soup.positions, &soup.indices, budget);
            parts::soup(
                &soup.positions,
                &merge::to_budget(&soup.positions, parts, budget),
            )
        }
    };
    unwrapped(&small, settings.edge())
}

fn merged(piece: &BakeScene) -> Soup {
    let mut out = Soup::default();
    let visible = piece.meshes.iter().filter(|m| m.cast_shadows.is_visible());
    for mesh in visible {
        // Per mesh: two buildings that touch stay two parts.
        let mut welded: Map<[u32; 3], u32> = Map::default();
        for tri in mesh.indices.chunks_exact(3) {
            let [a, b, c] = [tri[0], tri[1], tri[2]].map(|i| mesh.positions[i as usize]);
            let area = (b - a).cross(c - a).length_squared();
            if !(area.is_finite() && area > 0.0) {
                continue;
            }
            for p in [a, b, c] {
                // Makes `-0.0` `0.0`.
                let p = (p + Vec3::ZERO).to_array();
                let index = *welded.entry(p.map(f32::to_bits)).or_insert_with(|| {
                    out.positions.push(p);
                    out.positions.len() as u32 - 1
                });
                out.indices.push(index);
            }
        }
    }
    out
}

/// Scaled first so the unwrap's margin, in its reference texels, is that many of the atlas's.
fn unwrapped(soup: &Soup, atlas_edge: u32) -> Option<Geometry> {
    let corner = |i: u32| Vec3::from(soup.positions[i as usize]);
    let area = |t: &[u32]| {
        let [a, b, c] = [corner(t[0]), corner(t[1]), corner(t[2])];
        (b - a).cross(c - a).length() * 0.5
    };
    let side = soup.indices.chunks_exact(3).map(area).sum::<f32>().sqrt();
    let scale = atlas_edge as f32 / (REFERENCE_TEXELS_PER_UNIT * side);
    let scaled: Vec<[f32; 3]> = (soup.positions.iter())
        .map(|&p| (Vec3::from(p) * scale).to_array())
        .collect();
    let flat = unwrap(&scaled, &soup.indices, &LightmapUvSettings::default())?;
    let positions: Vec<[f32; 3]> = (flat.source.iter())
        .map(|&s| soup.positions[s as usize])
        .collect();
    let normals = area_weighted_normals(&positions, &flat.indices);
    let vertices = (positions.iter().zip(&normals).zip(&flat.uvs))
        .map(|((&p, &n), &uv)| StandInVertex {
            position: p.into(),
            normal: n.into(),
            uv: Vec2::from(uv),
        })
        .collect();
    Some(Geometry {
        vertices,
        indices: flat.indices,
    })
}

#[cfg(test)]
mod tests;
