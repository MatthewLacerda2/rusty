//! The detail layers `Material.ApplyStyle` lays over a broad surface, one a family.

use rusty::snyder::Image;
use serde_json::json;

use super::marks::unique_mark;
use super::{bake, graphs_in, library, maps, RES};

/// What the renderer's detail layer makes of an albedo at a scale of 1 (`forward/detail.wgsl`).
fn detailed(albedo: f32, red: f32) -> f32 {
    let d = red * 2.0 - 1.0;
    let end = if d < 0.0 { 0.0 } else { 1.0 };
    let root = albedo.sqrt();
    (root + (end - root) * d * d).powi(2)
}

/// Each texel as the share of `albedo` it leaves.
fn share(map: &Image, albedo: f32) -> Image {
    let mut out = map.clone();
    for p in out.pixels_mut() {
        let s = detailed(albedo, p[0]) / albedo;
        *p = [s, s, s, 1.0];
    }
    out
}

#[test]
fn every_familys_marks_stay_faint_tile_and_repeat_unseen() {
    let graphs = graphs_in(&library().join("marks"));
    let names = graphs.iter().map(|g| g.rsplit('/').next().unwrap());
    let known = ["ground.graph.json", "metal.graph.json", "wall.graph.json"];
    assert_eq!(names.collect::<Vec<_>>(), known);
    for path in &graphs {
        for seed in [0, 1, 77] {
            let map = bake(path, json!({}), seed, &["detail"], RES).remove(0);
            let bent = map.pixels().iter().any(|p| (p[1], p[3]) != (0.5, 0.5));
            assert!(!bent, "{path}: marks have no relief");
            // Charcoal to white plaster.
            for albedo in [0.06, 0.2, 0.7] {
                let left = share(&map, albedo);
                let shares = left.pixels().iter().map(|p| p[0]);
                let least = shares.clone().fold(f32::MAX, f32::min);
                let most = shares.clone().fold(0.0, f32::max);
                eprintln!("[marks] {path} seed {seed} on {albedo}: {least:.3} to {most:.3}");
                assert!(
                    least >= 0.85 && most <= 1.15,
                    "{path} on {albedo}: {least} to {most}"
                );
                assert!(least < 0.93, "{path}: something shows");
                let mean = shares.sum::<f32>() / (RES * RES) as f32;
                assert!(
                    (mean - 1.0).abs() < 0.07,
                    "{path}: the colour is kept, {mean}"
                );
            }
            let left = share(&map, 0.2);
            let faults = [unique_mark(&left), maps::seam(&left)];
            assert_eq!(faults, [None, None], "{path} seed {seed}");
        }
    }
}
