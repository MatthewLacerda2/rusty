//! Recast's compact heightfield: made for a bake or a tile rebuild, dropped after.

use glam::Vec3;

use super::tiles::TileGrid;
use crate::bake::{CellFrame, CellGrid, CellRect};

/// `ceiling` is `f32::INFINITY` when the sky is open. Recast's compact-heightfield span.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NavSpan {
    pub y: f32,
    pub ceiling: f32,
    pub area: u8,
    /// `y` stays the cell's highest point, which connectivity compares.
    pub surface: crate::Surface,
}

impl NavSpan {
    pub(crate) const FLAT: Self = Self {
        y: 0.0,
        ceiling: f32::INFINITY,
        area: crate::WALKABLE_AREA,
        surface: crate::Surface::FLAT,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SpanRef {
    pub gx: i32,
    pub gz: i32,
    pub index: u32,
}

/// A cell's spans are `spans[span_range(..)]`, bottom-up, stored per tile.
#[derive(Clone)]
pub struct SpanGrid {
    pub min_x: f32,
    pub max_x: f32,
    pub min_z: f32,
    pub max_z: f32,
    pub grid_spacing: f32,
    pub width: i32,
    pub height: i32,
    pub(crate) tiles: TileGrid,
    pub spans: Vec<NavSpan>,
    pub max_step: f32,
    /// Not part of the step rule (`links.rs`).
    pub max_slope: f32,
    pub agent_height: f32,
}

impl SpanGrid {
    /// No spans, on `g`'s frame and with its walkable rules.
    pub(crate) fn like(g: &crate::NavigationGraph) -> Self {
        Self {
            min_x: g.min_x,
            max_x: g.max_x,
            min_z: g.min_z,
            max_z: g.max_z,
            grid_spacing: g.grid_spacing,
            width: g.width,
            height: g.height,
            tiles: TileGrid::new(g.tiles),
            spans: Vec::new(),
            max_step: g.max_step,
            max_slope: g.max_slope,
            agent_height: g.agent_height,
        }
    }

    /// One flat open span per cell, on the default tile side.
    pub(crate) fn flat(min_x: f32, max_x: f32, min_z: f32, max_z: f32, spacing: f32) -> Self {
        let side = super::tile_side(super::DEFAULT_TILE_SIZE, spacing);
        let g = crate::NavigationGraph::empty(min_x, max_x, min_z, max_z, spacing, side);
        let mut out = Self::like(&g);
        let all = CellRect::all(&out);
        let mut cols = crate::bake::Columns::with_capacity(all.cells());
        (0..all.cells()).for_each(|_| cols.push_column([NavSpan::FLAT]));
        out.splice(all, &cols);
        out
    }

    /// The live spans; `spans.len()` counts dead ids too.
    pub fn span_count(&self) -> usize {
        self.spans.len() - self.tiles.dead as usize
    }

    pub fn tile_keys(&self) -> Vec<crate::TileKey> {
        self.tiles.keys()
    }

    /// `y` is discarded: which span of the column is meant is `snap.rs`'s job.
    pub fn world_to_grid(&self, pos: Vec3) -> (i32, i32) {
        let (x, z) = self.world_cell(pos);
        (x.clamp(0, self.width - 1), z.clamp(0, self.height - 1))
    }

    pub(crate) fn world_cell(&self, pos: Vec3) -> (i32, i32) {
        self.cell_frame().world_cell(pos)
    }

    pub fn cell_center(&self, gx: i32, gz: i32) -> Vec3 {
        self.cell_frame().cell_center(gx, gz)
    }

    pub fn span_world(&self, s: SpanRef) -> Vec3 {
        let mut w = self.cell_center(s.gx, s.gz);
        w.y = self.spans[s.index as usize].y;
        w
    }

    pub fn in_bounds(&self, gx: i32, gz: i32) -> bool {
        gx >= 0 && gx < self.width && gz >= 0 && gz < self.height
    }

    pub(crate) fn index(&self, gx: i32, gz: i32) -> usize {
        (gz * self.width + gx) as usize
    }

    pub fn span_range(&self, gx: i32, gz: i32) -> std::ops::Range<usize> {
        if !self.in_bounds(gx, gz) {
            return 0..0;
        }
        self.tiles.range(gx, gz)
    }

    pub fn spans_at(&self, gx: i32, gz: i32) -> &[NavSpan] {
        &self.spans[self.span_range(gx, gz)]
    }

    /// A test hook.
    #[doc(hidden)]
    pub fn is_walkable(&self, gx: i32, gz: i32) -> bool {
        !self.span_range(gx, gz).is_empty()
    }

    pub fn span_refs(&self) -> impl Iterator<Item = SpanRef> + '_ {
        self.span_refs_in(CellRect::all(self))
    }

    pub(crate) fn span_refs_in(&self, r: CellRect) -> impl Iterator<Item = SpanRef> + '_ {
        (r.z0..=r.z1).flat_map(move |gz| {
            (r.x0..=r.x1).flat_map(move |gx| {
                self.span_range(gx, gz).map(move |i| SpanRef {
                    gx,
                    gz,
                    index: i as u32,
                })
            })
        })
    }
}

impl CellGrid for SpanGrid {
    fn cell_frame(&self) -> CellFrame {
        CellFrame {
            width: self.width,
            height: self.height,
            spacing: self.grid_spacing,
            origin: self.tiles.origin,
        }
    }
}
