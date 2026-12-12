//! The NavMesh gizmo's shell half: `render` may not import `navigation`, so
//! the shell, which holds the graph, turns it into world-space triangles and hands
//! them to the renderer (`Renderer::set_navmesh`): the bake's polygons, or a
//! hand-built tile's spans. Nothing is built while the gizmo is off, or while the
//! Game tab is shown.

use glam::Vec3;

use rusty_core::application::{Gizmo, SceneGizmos};
use rusty_navigation::{
    CellRect, NavigationGraph, SpanRef, TileKey, TilePolyMesh, NOT_WALKABLE_AREA,
};
use rusty_render::{NavMeshPatch, NavMeshRevision, NavMeshSource, Renderer};

/// How far above its floor a span's quad is drawn, in metres.
pub(crate) const LIFT: f32 = 0.03;

/// A tile's side, in cells: one draw each.
pub(crate) const TILE: i32 = 32;

pub(super) fn hand(renderer: &mut Renderer, gizmos: &SceneGizmos, nav: &NavigationGraph) -> u64 {
    if !gizmos.on(Gizmo::NavMesh) {
        return 0;
    }
    let Some(plan) = plan(renderer.navmesh_revision(), nav) else {
        return 0;
    };
    let tiles = plan.tiles.into_iter().map(|t| (t, tile_triangles(nav, t)));
    renderer.set_navmesh(NavMeshPatch {
        revision: plan.revision,
        reset: plan.reset,
        tiles,
    })
}

pub(crate) struct Plan {
    pub revision: NavMeshRevision,
    pub reset: Option<usize>,
    pub tiles: Vec<usize>,
}

pub(crate) fn plan(last: Option<NavMeshRevision>, nav: &NavigationGraph) -> Option<Plan> {
    let revision = NavMeshRevision {
        source: source(nav),
        generation: nav.bake_generation,
        polygons: nav.polygon_revision(),
    };
    let dirty = match last {
        Some(last) if last == revision => return None,
        Some(last) if last.source == revision.source => dirty_tiles(nav, last),
        _ => None,
    };
    let count = (tiles_across(nav.width) * tiles_across(nav.height)) as usize;
    Some(match dirty {
        Some(tiles) => Plan {
            revision,
            reset: None,
            tiles,
        },
        None => Plan {
            revision,
            reset: Some(count),
            tiles: (0..count).collect(),
        },
    })
}

/// Its address and its grid's shape.
fn source(nav: &NavigationGraph) -> NavMeshSource {
    NavMeshSource {
        instance: std::ptr::from_ref(nav) as usize,
        width: nav.width,
        height: nav.height,
        grid: [nav.min_x, nav.min_z, nav.grid_spacing].map(f32::to_bits),
    }
}

fn tiles_across(cells: i32) -> i32 {
    (cells.max(0) + TILE - 1) / TILE
}

fn dirty_tiles(nav: &NavigationGraph, last: NavMeshRevision) -> Option<Vec<usize>> {
    let across = tiles_across(nav.width);
    let clamp = |v: i32, cells: i32| v.min(cells - 1).max(0) / TILE;
    let rebaked = nav.changes_since(last.generation)?;
    let built = nav.polygons_built_since(last.polygons)?;
    let rebaked = rebaked.into_iter().map(|r| nav.polygon_rect(r));
    let mut tiles = Vec::new();
    for r in rebaked.chain(built.iter().copied()) {
        for tz in clamp(r.z0, nav.height)..=clamp(r.z1, nav.height) {
            for tx in clamp(r.x0, nav.width)..=clamp(r.x1, nav.width) {
                tiles.push((tz * across + tx) as usize);
            }
        }
    }
    tiles.sort_unstable();
    tiles.dedup();
    Some(tiles)
}

pub(crate) fn tile_triangles(nav: &NavigationGraph, tile: usize) -> Vec<Vec3> {
    let across = tiles_across(nav.width).max(1) as usize;
    let (x0, z0) = ((tile % across) as i32 * TILE, (tile / across) as i32 * TILE);
    let rect = CellRect {
        x0,
        z0,
        x1: (x0 + TILE).min(nav.width) - 1,
        z1: (z0 + TILE).min(nav.height) - 1,
    };
    let mut out = Vec::new();
    let (lo, hi) = (nav.tile_of(rect.x0, rect.z0), nav.tile_of(rect.x1, rect.z1));
    for tz in lo.1..=hi.1 {
        for tx in lo.0..=hi.0 {
            match nav.tile_polygons((tx, tz)) {
                Some(m) => polygons(nav, m, rect, &mut out),
                None => spans(nav, (tx, tz), rect, &mut out),
            }
        }
    }
    out
}

/// Drawn in the tile holding its centre.
fn polygons(nav: &NavigationGraph, m: &TilePolyMesh, rect: CellRect, out: &mut Vec<Vec3>) {
    for (p, poly) in m.polys.iter().enumerate() {
        let corners = poly
            .vertices()
            .iter()
            .map(|&v| m.world(m.verts[v as usize]));
        let centre = corners.fold(Vec3::ZERO, |a, c| a + c) / f32::from(poly.count);
        let (gx, gz) = nav.world_to_grid(centre);
        if rect.contains(gx, gz) {
            for t in m.detail_triangles(p) {
                out.extend(t.map(|v| v + Vec3::Y * LIFT));
            }
        }
    }
}

fn spans(nav: &NavigationGraph, key: TileKey, rect: CellRect, out: &mut Vec<Vec3>) {
    for gz in rect.z0..=rect.z1 {
        for gx in rect.x0..=rect.x1 {
            if nav.tile_of(gx, gz) != key {
                continue;
            }
            for index in nav.span_range(gx, gz) {
                if nav.spans[index].area != NOT_WALKABLE_AREA {
                    let s = SpanRef {
                        gx,
                        gz,
                        index: index as u32,
                    };
                    out.extend(quad(nav, s));
                }
            }
        }
    }
}

/// The span's cell, its corners on its floor plane, as two triangles.
fn quad(nav: &NavigationGraph, s: SpanRef) -> [Vec3; 6] {
    let half = 0.5 * nav.grid_spacing;
    let c = nav.cell_center(s.gx, s.gz);
    let corner = |dx: f32, dz: f32| {
        let (x, z) = (c.x + dx * half, c.z + dz * half);
        Vec3::new(x, nav.surface_y(s, x, z) + LIFT, z)
    };
    let [a, b, cc, d] = [
        corner(-1.0, -1.0),
        corner(1.0, -1.0),
        corner(1.0, 1.0),
        corner(-1.0, 1.0),
    ];
    [a, b, cc, a, cc, d]
}

#[cfg(test)]
#[path = "navmesh_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "navmesh_patch_tests.rs"]
mod patch_tests;
