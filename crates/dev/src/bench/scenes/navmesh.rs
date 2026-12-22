//! The navmesh's rows: what it holds in memory and on disk, one tile's rebuild from the colliders
//! (a door opening in the tile with the most polygons), whole and by part, and the first path after
//! it.

use std::time::Instant;

use super::report::SceneReport;
use rusty_app::GameWorld;
use rusty_navigation::Phase;

pub(super) fn push(report: &mut SceneReport, world: &GameWorld) {
    let (scene, mut nav) = (world.scene().borrow(), world.nav().borrow_mut());
    if nav.polygon_count() == 0 {
        return;
    }
    let corners = nav.walkable_aabb();
    if let Some((lo, hi)) = corners {
        nav.calculate_path(lo, hi); // the island map a level's first path builds
    }
    report.push_value("nav_mb", mb(nav.mesh_bytes()));
    if let Some(bytes) = &scene.navmesh.bytes {
        report.push_value("nav_file_mb", mb(bytes.len()));
    }
    let busiest = nav.polygon_tiles().max_by_key(|(k, m)| (m.polys.len(), *k));
    if let Some((key, _)) = busiest {
        let mut parts = std::collections::BTreeMap::new();
        let start = Instant::now();
        let mut last = start;
        nav.rebuild_tile(&scene, key, &mut |part| {
            *parts.entry(part).or_insert(0.0) += ms(last);
            last = Instant::now();
        });
        report.push_value("nav_tile_rebuild_ms", ms(start));
        for (part, cost) in parts {
            report.push_value(row(part), cost);
        }
        if let Some((lo, hi)) = corners {
            nav.touch_tile(key);
            let start = Instant::now();
            nav.calculate_path(lo, hi);
            report.push_value("nav_first_path_ms", ms(start));
        }
    }
}

fn row(part: Phase) -> &'static str {
    match part {
        Phase::Raster => "nav_tile_raster_ms",
        Phase::Carve => "nav_tile_carve_ms",
        Phase::Erosion => "nav_tile_erosion_ms",
        Phase::Polygons => "nav_tile_polygons_ms",
        Phase::Sync => "nav_tile_sync_ms",
    }
}

fn mb(bytes: usize) -> f64 {
    (bytes as f64 / (1024.0 * 1024.0) * 10.0).round() / 10.0
}

fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1e3
}
