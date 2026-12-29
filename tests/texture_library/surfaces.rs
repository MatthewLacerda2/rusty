//! Each surface against its real self: how steep its relief is and how rough it is. Measured at
//! the density a level bakes at, 512 texels a metre.

use rusty::snyder::Image;
use serde_json::{json, Value};

use super::maps::spread_at;

/// `(material, steepest 95th-percentile tilt in degrees, lowest and highest roughness)`.
const ROWS: &[(&str, f32, [f32; 2])] = &[
    ("asphalt", 30.0, [0.80, 0.95]),
    ("brick_wall", 40.0, [0.80, 0.95]),
    ("ceramic_tile", 25.0, [0.05, 0.95]),
    ("concrete_poured", 15.0, [0.65, 0.90]),
    ("fabric_carpet", 30.0, [0.65, 1.0]),
    ("ground_sand_pebbles", 25.0, [0.60, 1.0]),
    ("metal_painted_worn", 10.0, [0.50, 0.65]),
    ("paint_smooth", 10.0, [0.50, 0.65]),
    ("paving_slabs", 20.0, [0.75, 0.90]),
    ("plaster_painted", 10.0, [0.45, 0.95]),
    ("steel_tread_plate", 30.0, [0.15, 0.90]),
    ("stone_smooth", 15.0, [0.65, 0.85]),
    ("wood_planks", 15.0, [0.55, 0.80]),
];

/// A half-metre swatch at 512 texels a metre: a bake's params and its size.
pub fn swatch(path: &str, more: Value) -> (Value, u32) {
    // A slab fills a swatch alone: two each way leave a joint inside for the seam check to know.
    let (own, res) = match name(path) {
        "paving_slabs" => (json!({ "tile_m": 1, "slab_m": 0.5 }), 512),
        // A tie hole keeps its size, so a small panel is nearly all hole.
        "concrete_poured" => (json!({ "tile_m": 1, "panel_m": 0.5 }), 512),
        _ => (json!({ "tile_m": 0.5 }), 256),
    };
    let mut params = own;
    if let (Some(p), Some(m)) = (params.as_object_mut(), more.as_object()) {
        p.extend(m.clone());
    }
    (params, res)
}

pub fn name(path: &str) -> &str {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.trim_end_matches(".graph.json")
}

/// The 95th-percentile angle between a normal map and flat, in degrees.
pub fn tilt(normal: &Image) -> f32 {
    let z = |p: &[f32; 4]| p[2] * 2.0 - 1.0;
    let angles = normal.pixels().iter().map(|p| z(p).clamp(-1.0, 1.0).acos());
    spread_at(angles.collect(), 0.95).to_degrees()
}

pub fn row_fail(path: &str, normal: &Image, rough: &Image) -> Vec<(&'static str, String)> {
    let Some(&(_, steepest, [low, high])) = ROWS.iter().find(|r| r.0 == name(path)) else {
        return vec![(
            "row",
            "has no row in `ROWS`: give it its real limits".into(),
        )];
    };
    let mut out = Vec::new();
    let t = tilt(normal);
    if t > steepest {
        let what = format!("95th-percentile tilt {t:.1}°, want ≤ {steepest}°: lower its depth");
        out.push(("tilt", what));
    }
    let red: Vec<f32> = rough.pixels().iter().map(|p| p[0]).collect();
    let (least, most) = (spread_at(red.clone(), 0.0), spread_at(red, 1.0));
    if least < low - 1e-3 || most > high + 1e-3 {
        let what = format!("{least:.3}–{most:.3}, want {low}–{high}");
        out.push(("roughness range", what));
    }
    out
}

#[test]
fn a_row_flags_steep_relief_a_stray_roughness_and_a_surface_without_one() {
    let normal = |deg: f32| {
        let (s, c) = deg.to_radians().sin_cos();
        Image::filled(8, [s * 0.5 + 0.5, 0.5, c * 0.5 + 0.5, 1.0])
    };
    let rough = |r: f32| Image::filled(8, [r, r, r, 1.0]);
    let rules = |m: &str, n: &Image, r: &Image| -> Vec<&str> {
        row_fail(m, n, r)
            .into_iter()
            .map(|(rule, _)| rule)
            .collect()
    };
    assert!(rules("brick_wall", &normal(39.0), &rough(0.9)).is_empty());
    assert_eq!(rules("brick_wall", &normal(41.0), &rough(0.9)), ["tilt"]);
    assert_eq!(
        rules("brick_wall", &normal(5.0), &rough(0.7)),
        ["roughness range"]
    );
    assert_eq!(rules("marzipan", &normal(5.0), &rough(0.9)), ["row"]);
}
