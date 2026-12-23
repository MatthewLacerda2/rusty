use glam::Vec3;

mod spans;
#[cfg(test)]
mod tests;
mod tiles;

pub use spans::{NavSpan, SpanGrid, SpanRef};
pub(crate) use tiles::Lattice;
#[cfg(test)]
pub(crate) use tiles::TileGrid;
pub use tiles::{TileKey, MAX_TILE_SIDE};

use crate::bake::{CellFrame, CellGrid};

pub use rusty_scene::nav_settings::{
    DEFAULT_GRID_SPACING, DEFAULT_MAX_SLOPE, DEFAULT_MAX_STEP, DEFAULT_TILE_SIZE,
};

/// Recast's polygon mesh per tile, keyed on a grid's tile lattice. It keeps no span.
pub struct NavigationGraph {
    pub min_x: f32,
    pub max_x: f32,
    pub min_z: f32,
    pub max_z: f32,
    pub grid_spacing: f32,
    pub width: i32,
    pub height: i32,
    pub(crate) tiles: Lattice,
    pub max_step: f32,
    /// Not part of the step rule (`links.rs`).
    pub max_slope: f32,
    pub agent_height: f32,
    /// Agents stamp the generation their path was planned against; a mismatch forces a re-plan.
    pub bake_generation: u64,
    pub area_costs: [f32; super::MAX_AREAS],
    pub(super) bake_state: Option<Box<super::bake::BakeState>>,
    /// The spans a graph written by hand (`new`, `set_column`) stands on.
    pub(crate) hand: Option<Box<SpanGrid>>,
    pub(super) offmesh: super::offmesh::OffMeshLinks,
    pub(super) static_watch: Option<super::bake::StaticWatch>,
    pub(super) tracked_scene: Option<(rusty_scene::SceneId, super::Start)>,
    pub(super) requests: std::cell::RefCell<super::request::PathQueue>,
    pub(super) islands: super::request::islands::Islands,
    pub(crate) polygons: std::collections::BTreeMap<TileKey, super::polymesh::TilePolyMesh>,
    pub(crate) polygon_builds: super::polymesh::PolygonBuilds,
    pub(crate) pieces: super::bake::Pieces,
    pub(crate) poly_log: super::poly::PolyLog,
    pub(crate) poly_links: super::poly::PolyLinks,
}

impl NavigationGraph {
    /// One flat open floor over the bounds, written by hand.
    pub fn new(min_x: f32, max_x: f32, min_z: f32, max_z: f32, spacing: f32) -> Self {
        let side = tile_side(DEFAULT_TILE_SIZE, spacing);
        let mut g = Self::empty(min_x, max_x, min_z, max_z, spacing, side);
        g.hand = Some(Box::new(SpanGrid::flat(
            min_x, max_x, min_z, max_z, spacing,
        )));
        g.rebuild_all_polygons();
        g
    }

    /// [`Self::new`] on tiles of `side` cells.
    #[cfg(test)]
    pub(crate) fn new_tiled(bounds: [f32; 4], spacing: f32, side: i32) -> Self {
        let [min_x, max_x, min_z, max_z] = bounds;
        let mut g = Self::empty(min_x, max_x, min_z, max_z, spacing, side);
        let mut hand = SpanGrid::like(&g);
        let all = crate::CellRect::all(&g);
        let mut cols = crate::bake::Columns::with_capacity(all.cells());
        (0..all.cells()).for_each(|_| cols.push_column([NavSpan::FLAT]));
        hand.splice(all, &cols);
        g.hand = Some(Box::new(hand));
        g.rebuild_all_polygons();
        g
    }

    pub(crate) fn empty(
        min_x: f32,
        max_x: f32,
        min_z: f32,
        max_z: f32,
        spacing: f32,
        side: i32,
    ) -> Self {
        let width = ((max_x - min_x) / spacing).ceil() as i32 + 1;
        let height = ((max_z - min_z) / spacing).ceil() as i32 + 1;
        let origin = (
            (min_x / spacing).round() as i32,
            (min_z / spacing).round() as i32,
        );
        Self {
            min_x,
            max_x,
            min_z,
            max_z,
            grid_spacing: spacing,
            width,
            height,
            tiles: Lattice::new(origin, width, height, side),
            max_step: DEFAULT_MAX_STEP,
            max_slope: DEFAULT_MAX_SLOPE,
            agent_height: super::DEFAULT_AGENT_HEIGHT,
            bake_generation: 0,
            area_costs: [super::MIN_AREA_COST; super::MAX_AREAS],
            bake_state: None,
            hand: None,
            offmesh: Default::default(),
            static_watch: None,
            tracked_scene: None,
            poly_log: Default::default(),
            poly_links: Default::default(),
            requests: Default::default(),
            islands: Default::default(),
            polygons: Default::default(),
            polygon_builds: Default::default(),
            pieces: Default::default(),
        }
    }

    pub fn tile_side(&self) -> i32 {
        self.tiles.side
    }

    pub fn tile_keys(&self) -> Vec<TileKey> {
        self.polygons.keys().copied().collect()
    }

    pub fn tile_count(&self) -> usize {
        self.polygons.len()
    }

    /// The polygons, the links landed on them and the island map.
    pub fn mesh_bytes(&self) -> usize {
        let polys: usize = self.polygons.values().map(|m| m.heap_bytes()).sum();
        polys + self.poly_links.heap_bytes() + self.islands.heap_bytes()
    }

    pub fn tile_of(&self, gx: i32, gz: i32) -> TileKey {
        self.tiles.key_of(gx, gz)
    }

    /// Clamped to the bounds.
    pub fn world_to_grid(&self, pos: Vec3) -> (i32, i32) {
        let (x, z) = self.world_cell(pos);
        (x.clamp(0, self.width - 1), z.clamp(0, self.height - 1))
    }

    pub(crate) fn world_cell(&self, pos: Vec3) -> (i32, i32) {
        self.cell_frame().world_cell(pos)
    }

    /// Bounds-independent: on the world lattice.
    pub fn cell_center(&self, gx: i32, gz: i32) -> Vec3 {
        self.cell_frame().cell_center(gx, gz)
    }

    pub fn in_bounds(&self, gx: i32, gz: i32) -> bool {
        gx >= 0 && gx < self.width && gz >= 0 && gz < self.height
    }
}

impl CellGrid for NavigationGraph {
    fn cell_frame(&self) -> CellFrame {
        CellFrame {
            width: self.width,
            height: self.height,
            spacing: self.grid_spacing,
            origin: self.tiles.origin,
        }
    }
}

/// 16 cells at least, as in Unity.
pub fn tile_side(tile_size: f32, spacing: f32) -> i32 {
    let size = match tile_size.is_finite() && tile_size > 0.0 {
        true => tile_size,
        false => DEFAULT_TILE_SIZE,
    };
    let side = (size / spacing).round();
    match side.is_finite() {
        true => side.clamp(16.0, MAX_TILE_SIDE as f32) as i32,
        false => 128,
    }
}
