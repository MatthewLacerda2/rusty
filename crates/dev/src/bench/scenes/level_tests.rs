use super::*;

fn drawn(cpu_ms: f64) -> RenderedFrame {
    RenderedFrame {
        cpu_ms,
        stages: vec![("extract", 2.0)],
        level_change: true,
        ..RenderedFrame::default()
    }
}

fn loads(ms: f64) -> FrameStats {
    let mut stats = FrameStats::default();
    stats.record("load_ms", 99.0);
    stats.record("load_ms", ms);
    stats
}

#[test]
fn a_change_is_as_long_as_its_longest_frame_and_the_rows_keep_the_worst_load() {
    let mut hitch_at_swap = Change::default();
    [4.0, 9.0, 5.0]
        .iter()
        .for_each(|ms| hitch_at_swap.before(*ms));
    hitch_at_swap.swap(40.0, &drawn(30.0), Some(0.5), &loads(20.0));
    [6.0, 12.0].iter().for_each(|ms| hitch_at_swap.after(*ms));
    let mut hitch_after = Change::default();
    hitch_after.before(3.0);
    hitch_after.swap(10.0, &drawn(8.0), Some(1.0), &loads(10.0));
    hitch_after.after(20.0);
    let rows = rows(&[hitch_at_swap, hitch_after]);
    let row = |metric: &str| {
        let row = rows.iter().find(|r| r.metric == metric);
        let row = row.unwrap_or_else(|| panic!("{metric}"));
        (row.avg, row.lo, row.hi)
    };
    assert_eq!(row("level_change_ms"), (30.0, 20.0, 40.0));
    assert_eq!(row("level_change.warm_ms"), (6.0, 3.0, 9.0));
    assert_eq!(row("level_change.swap_ms"), (25.0, 10.0, 40.0));
    assert_eq!(row("level_change.after_ms"), (16.0, 12.0, 20.0));
    assert_eq!(row("level_change.load_ms"), (15.0, 10.0, 20.0));
    assert_eq!(row("level_change.renderer_ms"), (11.5, 8.0, 15.0));
    assert_eq!(row("level_change.renderer_raw_ms"), (19.0, 8.0, 30.0));
    assert_eq!(row("level_change.renderer_clock_pct"), (75.0, 50.0, 100.0));
    assert_eq!(row("level_change.render.extract"), (1.5, 1.0, 2.0));
    assert_eq!(row("level_change.count.pipelines_built"), (0.0, 0.0, 0.0));
}
