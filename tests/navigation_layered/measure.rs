//! The CS:GO-sized level bakes into three stacked levels a path can climb through,
//! and (ignored by default) reports bake time and memory for the PR record.

use std::time::Instant;

use glam::Vec3;
use rusty::navigation::{NavPathStatus, NavigationGraph};

use super::{bake, heights, level};

#[test]
fn level_bakes_three_floors_and_connects_street_to_roof() {
    let mut scene = level::build();
    let g = bake(&mut scene, level::BOUNDS);
    // Block (0,0): first floor over x = 14..38, roof over its east half.
    let spans = g.baked_spans(&scene);
    let floors: Vec<f32> = spans.spans_at(32, 20).iter().map(|s| s.y).collect();
    assert_eq!(floors, vec![0.0, 4.0, 8.0], "street, first floor, roof");
    let path = g
        .path_between(Vec3::new(190.0, 0.0, 190.0), Vec3::new(30.0, 8.0, 15.0))
        .expect("street to roof via both ramps");
    let ys = heights(&g, &path);
    let last = *ys.last().expect("path");
    assert!(
        ys[0] == 0.0 && last > 7.5,
        "street to the roof storey: {ys:?}"
    );
    let smooth = g.calculate_path(Vec3::new(190.0, 0.0, 190.0), Vec3::new(30.0, 8.0, 15.0));
    assert_eq!(smooth.status, NavPathStatus::Complete);
    let end = smooth.corners.last().map_or(0.0, |c| c.y);
    let detail = rusty::navigation::DETAIL_MAX_ERROR_CELLS * g.grid_spacing;
    assert!(
        (end - 8.0).abs() <= detail,
        "on the roof, to the detail mesh's error: {end}"
    );
}

/// `cargo test --release --features dev --test integration -- --ignored --nocapture measure`
#[test]
// lint: allow(skip) a timing measurement, meaningful only in release; run by hand
#[ignore = "measurement for the PR record; run in release"]
fn measure_bake_time_and_memory() {
    for spacing in [1.0, 0.5, 0.25] {
        let mut scene = level::build();
        scene.nav_settings.grid_spacing = spacing;
        let start = Instant::now();
        let g = bake(&mut scene, level::BOUNDS);
        let elapsed = start.elapsed();
        report(spacing, elapsed.as_secs_f64() * 1e3, &g);
        let start = Instant::now();
        let path = g.path_between(Vec3::new(190.0, 0.0, 190.0), Vec3::new(30.0, 8.0, 15.0));
        let ms = start.elapsed().as_secs_f64() * 1e3;
        let len = path.map_or(0, |p| p.len());
        eprintln!("  street-to-roof A*: {len} polygons, {ms:.1} ms");
        let start = Instant::now();
        let smooth = g.calculate_path(Vec3::new(190.0, 0.0, 190.0), Vec3::new(30.0, 8.0, 15.0));
        let ms = start.elapsed().as_secs_f64() * 1e3;
        let n = smooth.corners.len();
        eprintln!("  CalculatePath (A* + funnel): {n} corners, {ms:.1} ms");
    }
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        let peak = status.lines().find(|l| l.starts_with("VmHWM"));
        eprintln!("process peak RSS: {}", peak.unwrap_or("n/a"));
    }
}

fn report(spacing: f32, ms: f64, g: &NavigationGraph) {
    let cells = (g.width * g.height) as usize;
    let bytes = g.mesh_bytes();
    eprintln!(
        "spacing {spacing}: {}x{} = {cells} cells, {} polygons, {:.2} MiB, bake {ms:.1} ms",
        g.width,
        g.height,
        g.polygon_count(),
        bytes as f64 / (1024.0 * 1024.0)
    );
}
