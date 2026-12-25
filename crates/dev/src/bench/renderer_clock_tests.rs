//! The renderer's CPU rows at the reference clock, across every table that holds them.

use rusty_core::frame_stats::FrameStats;

use super::clock::{kept_unscaled, UNSCALED_DELTA};
use super::sample::{sample, Speeds, Wall};
use super::scenes::report::{Row, SceneReport};
use super::{Samples, Summary};
use crate::capture::RenderedFrame;

#[test]
fn renderer_rows_are_scaled_by_the_draws_clock_and_keep_one_raw_row() {
    let frame = RenderedFrame {
        cpu_ms: 8.0,
        stages: vec![("scene", 4.0), ("ui.layout", 1.0), ("ui", 1.0)],
        ..RenderedFrame::default()
    };
    let mut samples = Samples::default();
    // The tick's clock is another: it is not the one the draw is scaled by.
    let speed = Speeds {
        cpu: Some(2.0),
        draw: Some(0.5),
        gpu: None,
    };
    let stats = FrameStats::default();
    sample(&mut samples, &stats, Some((&frame, Wall::default())), speed);
    let row = |k: &str| samples.values(k).to_vec();
    assert_eq!(row("renderer_ms"), [4.0]);
    assert_eq!(row("renderer_raw_ms"), [8.0]);
    assert_eq!(row("renderer_clock_pct"), [50.0]);
    assert_eq!(row("render.scene"), [2.0]);
    assert_eq!(row("render.ui"), [1.0]);
    assert_eq!(row("render.ui.layout"), [0.5]);
    assert_eq!(row("render.other"), [1.0]);
    assert_eq!(row("draw_outside_ms"), [-8.0], "less the draw as measured");
}

#[test]
fn a_renderer_row_kept_as_measured_is_told_from_one_kept_scaled() {
    let old = |m: &str| m.ends_with("renderer_ms");
    for row in ["renderer_ms", "render.scene", "render.ui.layout"] {
        assert!(kept_unscaled(row, old), "{row}");
        assert!(kept_unscaled(&format!("editor.{row}"), old), "editor.{row}");
        assert!(!kept_unscaled(row, |_| true), "{row}: kept has the raw row");
        assert!(!kept_unscaled(row, |_| false), "{row}: nothing kept");
    }
    for row in ["cpu_ms", "renderer_raw_ms", "gpu_ms", "prerender.x"] {
        assert!(!kept_unscaled(row, old), "{row}");
    }
}

fn scene(rows: &[(&str, f64)]) -> SceneReport {
    let rows = rows.iter().map(|&(m, v)| Row::value(m.into(), v));
    SceneReport {
        rows: rows.collect(),
        ..SceneReport::default()
    }
}

#[test]
fn a_scene_report_from_before_is_said_and_gets_no_change_for_the_renderer_rows() {
    let before = scene(&[
        ("renderer_ms", 4.0),
        ("render.scene", 2.0),
        ("wall_ms", 9.0),
    ]);
    let now = scene(&[
        ("renderer_ms", 2.0),
        ("render.scene", 1.0),
        ("renderer_raw_ms", 4.0),
        ("wall_ms", 6.0),
    ]);
    let warnings = now.against(Some(&before));
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("as measured"), "{}", warnings[0]);
    let text = now.render(Some(&before));
    let line = |m: &str| text.lines().find(|l| l.starts_with(m)).unwrap().to_string();
    for row in ["renderer_ms", "render.scene"] {
        assert!(line(row).ends_with(UNSCALED_DELTA), "{}", line(row));
    }
    assert!(line("wall_ms").contains('%'), "{}", line("wall_ms"));
    assert!(now.against(Some(&now)).is_empty());
    assert!(!now.render(Some(&now)).contains(UNSCALED_DELTA));
}

#[test]
fn a_bench_report_from_before_gets_no_change_for_the_renderer_rows() {
    let report = |rows: &[(&str, f64)]| super::Report {
        metrics: rows
            .iter()
            .map(|&(m, v)| (m.to_string(), Summary::new(v, v)))
            .collect(),
        ..super::Report::default()
    };
    let before = report(&[("renderer_ms", 4.0)]);
    let now = report(&[("renderer_ms", 2.0), ("renderer_raw_ms", 4.0)]);
    let line = |r: &super::Report| {
        let text = now.render(Some(r));
        let found = text.lines().find(|l| l.starts_with("renderer_ms"));
        found.unwrap().to_string()
    };
    assert!(line(&before).ends_with(UNSCALED_DELTA), "{}", line(&before));
    assert!(line(&now).ends_with('='), "{}", line(&now));
}
