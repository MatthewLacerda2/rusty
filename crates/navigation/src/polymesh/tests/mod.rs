mod bake;
mod changes;
mod doorway;
mod pieces;
mod saved;
mod shapes;

use std::collections::{BTreeSet, VecDeque};

use glam::Vec3;

use crate::test_support::add_floor;
use crate::{NavBounds, NavigationGraph, TileKey, NO_NEIGHBOUR, TILE_EDGE};
use rusty_scene::Scene;

/// A floor over `bounds` (and past it), 0.5 m cells, 8 m tiles.
fn floored(x1: f32, z1: f32) -> Scene {
    let mut scene = Scene::new();
    let s = &mut scene.nav_settings;
    s.bounds = Some(NavBounds::new(0.0, x1, 0.0, z1));
    (s.grid_spacing, s.tile_size, s.agent_radius) = (0.5, 8.0, 0.5);
    add_floor(&mut scene, -2.0, x1 + 2.0, -2.0, z1 + 2.0);
    scene
}

fn baked(scene: &Scene) -> NavigationGraph {
    let mut g = NavigationGraph::from_scene(scene);
    g.bake(scene);
    g
}

/// Every polygon, by tile, as its world corners: the mesh whatever the indices.
fn polygons(g: &NavigationGraph) -> Vec<(TileKey, Vec<Vec<Vec3>>)> {
    g.polygon_tiles()
        .map(|(k, m)| {
            let polys = m.polys.iter().map(|p| {
                p.vertices()
                    .iter()
                    .map(|&v| m.world(m.verts[v as usize]))
                    .collect()
            });
            (k, polys.collect())
        })
        .collect()
}

/// The polygon whose detail surface lies under `at` within `reach` up or down.
fn poly_at(g: &NavigationGraph, at: Vec3, reach: f32) -> Option<(TileKey, usize)> {
    let key = g.tile_of(g.world_cell(at).0, g.world_cell(at).1);
    let m = g.tile_polygons(key)?;
    let (p, q) = m.nearest_polygon(at, Vec3::new(0.01, reach, 0.01))?;
    ((q.x - at.x).abs() < 1e-4 && (q.z - at.z).abs() < 1e-4).then_some((key, p))
}

/// The tile across `side` that holds the same border edge, and its polygon there.
fn across(
    g: &NavigationGraph,
    key: TileKey,
    a: Vec3,
    b: Vec3,
    side: u16,
) -> Option<(TileKey, usize)> {
    let d = [(-1, 0), (0, 1), (1, 0), (0, -1)][side as usize];
    let next = (key.0 + d.0, key.1 + d.1);
    let m = g.tile_polygons(next)?;
    let back = TILE_EDGE | ((side + 2) & 3);
    m.polys
        .iter()
        .position(|p| {
            let n = p.count as usize;
            (0..n).any(|e| {
                let (c, d) = (
                    m.world(m.verts[p.verts[e] as usize]),
                    m.world(m.verts[p.verts[(e + 1) % n] as usize]),
                );
                p.neis[e] == back && c == b && d == a
            })
        })
        .map(|p| (next, p))
}

/// Whether polygons join `from` to `to`, across tiles too.
fn joined(g: &NavigationGraph, from: Vec3, to: Vec3) -> bool {
    let (Some(start), Some(goal)) = (poly_at(g, from, 0.5), poly_at(g, to, 0.5)) else {
        panic!("no polygon under {from} or {to}");
    };
    let mut seen = BTreeSet::from([start]);
    let mut queue = VecDeque::from([start]);
    while let Some((key, p)) = queue.pop_front() {
        if (key, p) == goal {
            return true;
        }
        let m = g.tile_polygons(key).expect("a built tile");
        let poly = m.polys[p];
        let n = poly.count as usize;
        for e in 0..n {
            let nei = poly.neis[e];
            let step = match nei {
                NO_NEIGHBOUR => None,
                _ if nei & TILE_EDGE != 0 => {
                    let w = |i: usize| m.world(m.verts[poly.verts[i] as usize]);
                    across(g, key, w(e), w((e + 1) % n), nei & 3)
                }
                _ => Some((key, nei as usize)),
            };
            if let Some(s) = step.filter(|s| seen.insert(*s)) {
                queue.push_back(s);
            }
        }
    }
    false
}

/// The worst gap between the detail surface and a span's surface, at every walkable cell centre
/// a polygon covers.
fn worst_detail_error(g: &NavigationGraph, scene: &Scene) -> f32 {
    let mut worst = 0.0f32;
    let spans = g.baked_spans(scene);
    for s in spans.span_refs() {
        let c = g.cell_center(s.gx, s.gz);
        let y = spans.surface_y(s, c.x, c.z);
        let at = Vec3::new(c.x, y, c.z);
        if let Some((key, p)) = poly_at(g, at, 0.6) {
            let q = g.tile_polygons(key).expect("built").closest_point(p, at);
            worst = worst.max((q.y - y).abs());
        }
    }
    worst
}
