//! Test hooks: lookups on a bake's spans (`baked_spans`) and its polygons.

use super::bake_pinned;
use crate::{NavigationGraph, SpanGrid, SpanRef, ALL_AREAS};
use glam::Vec3;
use rusty_scene::Scene;

/// A bake and the spans it made.
pub struct Baked {
    pub nav: NavigationGraph,
    pub grid: SpanGrid,
}

impl Baked {
    pub fn of(nav: NavigationGraph, scene: &Scene) -> Self {
        let grid = nav.baked_spans(scene);
        Self { nav, grid }
    }

    pub fn bake(&mut self, scene: &Scene) {
        self.nav.bake(scene);
        self.grid = self.nav.baked_spans(scene);
    }
}

impl std::ops::Deref for Baked {
    type Target = SpanGrid;

    fn deref(&self) -> &SpanGrid {
        &self.grid
    }
}

/// [`bake_pinned`], with its spans.
pub fn bake_pinned_spans(scene: &mut Scene) -> Baked {
    let nav = bake_pinned(scene);
    Baked::of(nav, scene)
}

/// An edit-mode sync, then the unchanged one that rebuilds what it marked.
pub fn settle(g: &mut NavigationGraph, scene: &Scene) -> crate::Rebake {
    let rebake = g.sync(scene);
    g.sync(scene);
    rebake
}

/// Panics when the cell has none.
pub fn ground(g: &SpanGrid, gx: i32, gz: i32) -> SpanRef {
    let range = g.span_range(gx, gz);
    let index = range.start;
    assert!(!range.is_empty(), "cell ({gx},{gz}) has no span");
    SpanRef {
        gx,
        gz,
        index: index as u32,
    }
}

pub fn floors(g: &SpanGrid, gx: i32, gz: i32) -> Vec<f32> {
    g.spans_at(gx, gz).iter().map(|s| s.y).collect()
}

/// Every cell's spans, row by row.
pub fn mesh_cells(g: &SpanGrid) -> Vec<Vec<crate::NavSpan>> {
    let cells = (0..g.height).flat_map(|gz| (0..g.width).map(move |gx| (gx, gz)));
    cells.map(|(gx, gz)| g.spans_at(gx, gz).to_vec()).collect()
}

/// Cell by cell, whatever ids the tiles gave them.
pub fn assert_same_spans(a: &SpanGrid, b: &SpanGrid) {
    assert_eq!((a.width, a.height), (b.width, b.height), "the grids differ");
    let bits = |g: &SpanGrid| -> Vec<Vec<(u32, u32, u8)>> {
        let cells = (0..g.height).flat_map(|gz| (0..g.width).map(move |gx| (gx, gz)));
        cells
            .map(|(gx, gz)| {
                let spans = g.spans_at(gx, gz).iter();
                spans
                    .map(|s| (s.y.to_bits(), s.ceiling.to_bits(), s.area))
                    .collect()
            })
            .collect()
    };
    let counts = |c: &Vec<Vec<_>>| c.iter().map(Vec::len).collect::<Vec<_>>();
    let (a, b) = (bits(a), bits(b));
    assert_eq!(counts(&a), counts(&b), "per-cell span counts differ");
    assert_eq!(a, b, "span heights or areas differ");
}

/// Tile by tile, with the links.
pub fn assert_same_mesh(a: &NavigationGraph, b: &NavigationGraph) {
    assert_eq!((a.width, a.height), (b.width, b.height), "the grids differ");
    assert_eq!(a.tile_keys(), b.tile_keys(), "the tiles differ");
    for key in a.tile_keys() {
        assert_eq!(
            a.tile_polygons(key),
            b.tile_polygons(key),
            "tile {key:?} differs"
        );
    }
    let links = |g: &NavigationGraph| g.offmesh_links().cloned().collect::<Vec<_>>();
    assert_eq!(links(a), links(b), "the off-mesh links differ");
}

/// Whether a complete path joins two points on the polygons.
pub fn arrives_at(g: &NavigationGraph, from: Vec3, to: Vec3) -> bool {
    let (Some(a), Some(b)) = (g.poly_under(from), g.poly_under(to)) else {
        return false;
    };
    g.find_path_masked((a, from), (b, to), ALL_AREAS).1
}

/// `spans` are `g`'s bake's.
pub fn arrives(g: &NavigationGraph, spans: &SpanGrid, from: SpanRef, to: SpanRef) -> bool {
    let at = |s: SpanRef| {
        let w = spans.span_world(s);
        let p = glam::Vec3::new(w.x, spans.surface_y(s, w.x, w.z), w.z);
        g.poly_under(p).map(|r| (r, p))
    };
    let (Some(a), Some(b)) = (at(from), at(to)) else {
        return false;
    };
    g.find_path_masked(a, b, ALL_AREAS).1
}
