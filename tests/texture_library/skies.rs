//! The skies (`library/skies/`) are 2:1 equirectangular panoramas, not tiling surfaces: they
//! wrap left to right only, the top row is one point of the sky, and the sun or moon sits where
//! the documented light rotation (`(-height, azimuth, 0)`) comes from.

use rusty::core::project::ContentRoots;
use rusty::edit::authoring::material::load_recipe;
use rusty::snyder::recipe::TextureRecipe;
use rusty::snyder::{evaluate_with, Image};
use serde_json::{json, Value};

use super::{graphs_in, library, maps::seam_on};

const W: u32 = 512;

pub fn skies() -> Vec<String> {
    let found = graphs_in(&library().join("skies"));
    assert_eq!(found.len(), 4, "morning, afternoon, evening, night");
    found
}

fn bake(path: &str, params: Value, seed: u64) -> Image {
    bake_at(path, params, seed, W)
}

/// The sky at `width` × half of it.
pub fn bake_at(path: &str, params: Value, seed: u64, width: u32) -> Image {
    let node = json!({ "id": "s", "op": "graph", "path": path, "params": params, "seed": seed });
    let outer = json!({ "size": [width, width / 2], "nodes": [node] });
    let recipe: TextureRecipe = serde_json::from_value(outer).expect("the instance parses");
    let roots = ContentRoots::new(&crate::temp::dir());
    let loaded = load_recipe(&recipe, &roots).unwrap_or_else(|e| panic!("{path}: {e}"));
    evaluate_with(&loaded.recipe, &loaded.sources).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// Whether two skies differ by enough to see.
fn visibly(a: &Image, b: &Image) -> bool {
    let apart = |(p, q): (&[f32; 4], &[f32; 4])| (0..3).any(|c| (p[c] - q[c]).abs() > 0.05);
    a.pixels().iter().zip(b.pixels()).any(apart)
}

#[test]
fn every_sky_meets_left_to_right_and_does_not_pinch_overhead() {
    for path in skies() {
        let sky = bake(&path, json!({}), 0);
        if let Some(seam) = seam_on(&sky, true) {
            panic!("{path}: {seam}");
        }
        // The top row looks almost straight up in every column.
        let top = &sky.pixels()[..W as usize];
        for c in 0..3 {
            let mean = top.iter().map(|p| p[c]).sum::<f32>() / W as f32;
            let off = top.iter().map(|p| (p[c] - mean).abs()).sum::<f32>() / W as f32;
            assert!(
                off < 0.02,
                "{path}: channel {c} varies by {off} at the zenith"
            );
        }
    }
}

#[test]
fn every_sky_is_deterministic_and_takes_its_seed_and_cloud_cover() {
    for path in skies() {
        let base = bake(&path, json!({}), 0);
        assert!(
            base == bake(&path, json!({}), 0),
            "{path}: two bakes differ"
        );
        let reseeded = bake(&path, json!({}), 7);
        assert!(visibly(&base, &reseeded), "{path}: the seed");
        let overcast = bake(&path, json!({ "cloud_cover": 1.0 }), 0);
        assert!(visibly(&base, &overcast), "{path}: cloud_cover");
    }
}

#[test]
fn the_sun_or_moon_is_drawn_where_the_light_comes_from() {
    for path in skies() {
        let body = if path.contains("night") {
            "moon"
        } else {
            "sun"
        };
        let (height, azimuth) = (40.0_f32, 70.0_f32);
        let mut params = json!({ "cloud_cover": 0.0 });
        params[format!("{body}_height")] = json!(height);
        params[format!("{body}_azimuth")] = json!(azimuth);
        if body == "sun" {
            params["high_cloud"] = json!(0.0);
        }
        // At 1024 a 0.53° disc always covers a texel.
        let sky = bake_at(&path, params, 0, 1024);
        let (h, a) = (height.to_radians(), azimuth.to_radians());
        let want = [h.cos() * a.sin(), h.sin(), h.cos() * a.cos()];
        // A pixel towards the light and one towards it turned 90° about the zenith, each found
        // by inverting the sky shader's `equirect_uv`.
        let at = |d: [f32; 3]| {
            let u = (d[2].atan2(d[0]) / std::f32::consts::TAU + 0.5) * 1024.0;
            let v = d[1].acos() / std::f32::consts::PI * 512.0;
            let p = sky.get_wrapped(u as i64, v as i64);
            p[0] + p[1] + p[2]
        };
        let aside = [want[2], want[1], -want[0]];
        let (lit, dark) = (at(want), at(aside));
        assert!(
            lit > 3.0 && lit > dark + 2.0,
            "{path}: {lit} at the {body}, {dark} aside"
        );
    }
}

#[test]
fn a_moon_below_the_horizon_is_not_drawn_on_the_ground() {
    let night = skies()
        .into_iter()
        .find(|p| p.contains("night"))
        .expect("a night sky");
    let params = json!({ "moon_height": -2.0, "cloud_cover": 0.0 });
    let sky = bake_at(&night, params, 0, 1024);
    let ground = &sky.pixels()[1024 * 259..];
    let brightest = ground.iter().map(|p| p[1]).fold(0.0_f32, f32::max);
    assert!(brightest < 0.5, "{brightest} on the ground");
}
