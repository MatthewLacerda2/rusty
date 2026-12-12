//! The navmesh's rows: what it holds in memory and on disk, one tile's rebuild from the colliders
//! (a door opening in the tile with the most polygons) and a first path's island map.

use std::time::Instant;

use super::report::SceneReport;
use rusty_app::GameWorld;

pub(super) fn push(report: &mut SceneReport, world: &GameWorld) {
    let (scene, mut nav) = (world.scene().borrow(), world.nav().borrow_mut());
    if nav.polygon_count() == 0 {
        return;
    }
    report.push_value("nav_mb", mb(nav.mesh_bytes()));
    if let Some(bytes) = &scene.navmesh.bytes {
        report.push_value("nav_file_mb", mb(bytes.len()));
    }
    let busiest = nav.polygon_tiles().max_by_key(|(k, m)| (m.polys.len(), *k));
    if let Some((key, _)) = busiest {
        let start = Instant::now();
        nav.rebuild_tile(&scene, key);
        report.push_value("nav_tile_rebuild_ms", ms(start));
    }
    if let Some((lo, hi)) = nav.walkable_aabb() {
        nav.forget_islands();
        let start = Instant::now();
        nav.calculate_path(lo, hi);
        report.push_value("nav_first_path_ms", ms(start));
    }
}

fn mb(bytes: usize) -> f64 {
    (bytes as f64 / (1024.0 * 1024.0) * 10.0).round() / 10.0
}

fn ms(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1e3
}
