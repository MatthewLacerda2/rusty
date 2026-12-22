//! Recast's polygon mesh per tile, built from the eroded spans: what every query reads.
//! Vertices sit on the tile's half-cell lattice.

mod build;
mod compact;
mod contour;
mod deferred;
mod detail;
mod heights;
mod merge;
mod regions;
mod simplify;
#[cfg(test)]
mod tests;
mod tree;
mod triangulate;

use glam::Vec3;

pub(crate) use deferred::PolygonBuilds;
pub use deferred::Rebuilt;
pub use heights::{HeightCell, STAND_TOLERANCE};
pub use tree::BvNode;

pub const MAX_POLY_VERTS: usize = 6;

/// In cells (Recast's default).
pub const MAX_EDGE_ERROR: f32 = 1.3;

/// One cell height: half a cell's side, the grid having no vertical voxel.
pub const DETAIL_MAX_ERROR_CELLS: f32 = 0.5;

/// Metres between the cuts of a tile-border edge (Recast's `maxEdgeLen`).
pub const BORDER_CUT: f32 = 4.0;

pub const NO_NEIGHBOUR: u16 = u16::MAX;

/// `TILE_EDGE | side`, sides 0 −x, 1 +z, 2 +x, 3 −z: Detour's portal.
pub const TILE_EDGE: u16 = 0x8000;

/// `x`, `z` in half cells from the tile's lowest corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PolyVert {
    pub x: u16,
    pub z: u16,
    pub y: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DetailVert {
    pub x: f32,
    pub z: f32,
    pub y: f32,
}

/// Counter-clockwise seen from above; `neis[i]` is across edge `i`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Poly {
    pub verts: [u16; MAX_POLY_VERTS],
    pub neis: [u16; MAX_POLY_VERTS],
    pub count: u8,
    pub area: u8,
}

impl Poly {
    pub fn vertices(&self) -> &[u16] {
        &self.verts[..self.count as usize]
    }

    pub fn neighbours(&self) -> &[u16] {
        &self.neis[..self.count as usize]
    }
}

/// Detour's `dtPolyDetail`: an index past the vertices names a detail vertex.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PolyDetail {
    pub vert_base: u32,
    pub vert_count: u8,
    pub tri_base: u32,
    pub tri_count: u8,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TilePolyMesh {
    pub corner: (i32, i32),
    pub half: f32,
    pub verts: Vec<PolyVert>,
    pub polys: Vec<Poly>,
    pub detail: Vec<PolyDetail>,
    pub detail_verts: Vec<DetailVert>,
    pub detail_tris: Vec<[u8; 3]>,
    pub tree: Vec<BvNode>,
    /// Sorted by polygon, then cell.
    pub heights: Vec<HeightCell>,
}

impl TilePolyMesh {
    pub(crate) fn empty(key: crate::TileKey, side: i32, spacing: f32) -> Self {
        Self {
            corner: (2 * key.0 * side - 1, 2 * key.1 * side - 1),
            half: 0.5 * spacing,
            ..Default::default()
        }
    }

    pub fn world(&self, v: PolyVert) -> Vec3 {
        let at = |c: i32, h: u16| (c + i32::from(h)) as f32 * self.half;
        Vec3::new(at(self.corner.0, v.x), v.y, at(self.corner.1, v.z))
    }

    pub fn detail_world(&self, v: DetailVert) -> Vec3 {
        let at = |c: i32, h: f32| (c as f32 + h) * self.half;
        Vec3::new(at(self.corner.0, v.x), v.y, at(self.corner.1, v.z))
    }

    pub fn detail_triangles(&self, poly: usize) -> impl Iterator<Item = [Vec3; 3]> + '_ {
        let (p, d) = (&self.polys[poly], self.detail[poly]);
        let tris = &self.detail_tris[d.tri_base as usize..][..d.tri_count as usize];
        let vert = move |i: u8| match (i as usize).checked_sub(p.count as usize) {
            None => self.world(self.verts[p.verts[i as usize] as usize]),
            Some(extra) => self.detail_world(self.detail_verts[d.vert_base as usize + extra]),
        };
        tris.iter().map(move |t| t.map(vert))
    }

    /// Its arrays' memory.
    pub fn heap_bytes(&self) -> usize {
        fn of<T>(v: &Vec<T>) -> usize {
            v.capacity() * std::mem::size_of::<T>()
        }
        of(&self.verts)
            + of(&self.polys)
            + of(&self.detail)
            + of(&self.detail_verts)
            + of(&self.detail_tris)
            + of(&self.tree)
            + of(&self.heights)
    }

    pub(crate) fn rebuild_tree(&mut self) {
        self.tree = tree::build(self);
    }
}

impl crate::NavigationGraph {
    pub fn tile_polygons(&self, key: crate::TileKey) -> Option<&TilePolyMesh> {
        self.polygons.get(&key)
    }

    pub fn polygon_tiles(&self) -> impl Iterator<Item = (crate::TileKey, &TilePolyMesh)> {
        self.polygons.iter().map(|(&k, m)| (k, m))
    }

    pub fn polygon_count(&self) -> usize {
        self.polygons.values().map(|m| m.polys.len()).sum()
    }
}

impl crate::NavigationGraph {
    pub(crate) fn shift_polygons(&mut self, by: crate::TileKey) {
        let side = self.tiles.side;
        let moved = std::mem::take(&mut self.polygons)
            .into_iter()
            .map(|(k, mut m)| {
                m.corner = (m.corner.0 + 2 * side * by.0, m.corner.1 + 2 * side * by.1);
                m.tree = tree::build(&m);
                ((k.0 + by.0, k.1 + by.1), m)
            });
        self.polygons = moved.collect();
        self.polygons_changed(None);
    }
}
