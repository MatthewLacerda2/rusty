use crate::capture::RenderedFrame;
use crate::stats::{record_window, window_ended, WindowFrame};
use rusty_core::frame_stats::FrameStats;
use rusty_render::{OpCounts, RenderCounters};

fn frame(level_change: bool, cpu_ms: f64) -> WindowFrame {
    let ops = OpCounts {
        pipelines_built: 2,
        ..OpCounts::default()
    };
    let render = RenderedFrame {
        counters: RenderCounters {
            ops,
            draw_calls: 7,
            ..RenderCounters::default()
        },
        cpu_ms,
        stages: vec![("extract", 5.0), ("solids.batch", 1.5)],
        level_change,
        ..RenderedFrame::default()
    };
    WindowFrame {
        render: Some(render),
        ..WindowFrame::default()
    }
}

#[test]
fn a_level_changes_frame_alone_records_its_split_and_its_wall() {
    let mut stats = FrameStats::default();
    for (level_change, ms) in [(false, 3.0), (true, 40.0), (false, 4.0)] {
        record_window(&mut stats, &frame(level_change, ms), true);
        window_ended(&mut stats, ms + 10.0);
    }
    let one = |key: &str| {
        let s = stats.get(key).unwrap_or_else(|| panic!("{key}"));
        assert_eq!(s.samples, 1, "{key}: the level change's frame alone");
        s.last
    };
    assert_eq!(one("level_change_renderer_ms"), 40.0);
    assert_eq!(one("level_change_wall_ms"), 50.0);
    assert_eq!(one("level_change_extract_ms"), 5.0);
    assert_eq!(one("level_change_solids_batch_ms"), 1.5);
    assert_eq!(one("level_change_pipelines_built"), 2.0);
    assert!(
        stats.get("level_change_draw_calls").is_none(),
        "drawn, not made"
    );
    assert_eq!(stats.get("wall_ms").map(|s| s.samples), Some(3));
}
