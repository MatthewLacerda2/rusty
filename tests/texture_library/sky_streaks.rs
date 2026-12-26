//! The day skies' thin clouds overhead: no edge runs straight along the cloud layer's axes.

use rusty::snyder::Image;
use serde_json::json;

use super::skies::{bake_at, skies};

/// Samples a side of the patch.
const N: usize = 256;
/// Half the patch's side, in cloud heights: about 40° from the zenith.
const HALF: f32 = 0.8;
/// An edge: a step in the file's channels, summed.
const STRONG: f32 = 0.03;
/// Samples, about 12° overhead; a straight side of a stretched noise cell runs past 40.
const RUN: usize = 34;

/// The inverse of `parts/layer_uv` and the sky shader's `equirect_uv`.
fn on_the_layer(sky: &Image) -> Vec<[f32; 3]> {
    let (w, h) = (sky.width() as f32, sky.height() as i64);
    let at = |i: usize| (i as f32 + 0.5) / N as f32 * 2.0 * HALF - HALF;
    let srgb = |c: f32| match c <= 0.003_130_8 {
        true => c * 12.92,
        false => 1.055 * c.powf(1.0 / 2.4) - 0.055,
    };
    let sample = |px: f32, pz: f32| {
        // The direction whose `xz / (y + 0.09)` is `(px, pz)`.
        let r2 = px * px + pz * pz;
        let (a, b, c) = (1.0 + r2, 0.18 * r2, 0.0081 * r2 - 1.0);
        let y = (-b + (b * b - 4.0 * a * c).sqrt()) / (2.0 * a);
        let u = (pz.atan2(px) / std::f32::consts::TAU + 0.5) * w - 0.5;
        let v = y.min(1.0).acos() / std::f32::consts::PI * h as f32 - 0.5;
        let (fu, fv) = (u - u.floor(), v - v.floor());
        let p =
            |i: i64, j: i64| sky.get_wrapped(u as i64 + i, (v.floor() as i64 + j).clamp(0, h - 1));
        let (p00, p10, p01, p11) = (p(0, 0), p(1, 0), p(0, 1), p(1, 1));
        std::array::from_fn(|k| {
            let top = p00[k] * (1.0 - fu) + p10[k] * fu;
            let low = p01[k] * (1.0 - fu) + p11[k] * fu;
            srgb((top * (1.0 - fv) + low * fv).max(0.0))
        })
    };
    (0..N * N).map(|i| sample(at(i % N), at(i / N))).collect()
}

/// The longest run of crests of a strong step, of one sign, on one line; `along`: constant z.
fn longest_straight_edge(layer: &[[f32; 3]], along: bool) -> usize {
    let value = |line: usize, i: usize| {
        let p = layer[if along { line * N + i } else { i * N + line }];
        p[0] + p[1] + p[2]
    };
    let mut best = 0;
    for sign in [1.0, -1.0] {
        let step = |line: usize, i: usize| sign * (value(line + 1, i) - value(line, i));
        for line in 1..N - 2 {
            let mut run = 0;
            for i in 0..N {
                let d = step(line, i);
                let crest = d > STRONG && d >= step(line - 1, i) && d > step(line + 1, i);
                run = if crest { run + 1 } else { 0 };
                best = best.max(run);
            }
        }
    }
    best
}

#[test]
fn the_measure_flags_a_straight_edge_and_passes_a_curved_one() {
    let layer = |edge: fn(usize) -> usize| -> Vec<[f32; 3]> {
        (0..N * N)
            .map(|i| [f32::from(u8::from(i / N > edge(i % N))); 3])
            .collect()
    };
    let straight = layer(|_| N / 2);
    assert_eq!(longest_straight_edge(&straight, true), N);
    let curved = layer(|x| (N as f32 / 2.0 + 20.0 * (x as f32 / 20.0).sin()) as usize);
    assert!(longest_straight_edge(&curved, true) <= RUN);
}

#[test]
fn a_day_skys_thin_clouds_have_no_straight_edge_overhead() {
    let params = json!({ "cloud_cover": 0.0, "high_cloud": 1.0 });
    for path in skies().iter().filter(|p| !p.contains("night")) {
        let layer = on_the_layer(&bake_at(path, params.clone(), 0, 1024));
        for along in [true, false] {
            let run = longest_straight_edge(&layer, along);
            assert!(
                run <= RUN,
                "{path}: an edge runs straight for {run} samples"
            );
        }
    }
}
