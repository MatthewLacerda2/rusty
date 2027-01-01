use super::{GpuPass, GpuTimer, GpuTimes, Pair};

#[test]
fn ticks_sum_per_pass_kind_in_frame_order() {
    // Two shadow sweeps and a forward pass, back to back, at 1 ns per tick.
    let ticks = [1, 1_000_001, 1_000_001, 1_500_001, 2_000_001, 4_000_001];
    let passes = [GpuPass::Shadows, GpuPass::Shadows, GpuPass::Forward];
    let times = GpuTimes::from_ticks(&ticks, &passes.map(Pair::from), 1.0);
    assert_eq!(
        times.passes,
        vec![(GpuPass::Shadows, 1.5), (GpuPass::Forward, 2.0)]
    );
    assert_eq!(times.total_ms(), 3.5);
}

#[test]
fn an_overlapping_pass_is_charged_only_past_the_work_ahead_of_it() {
    let ticks = [1, 11, 3, 12, 13, 14];
    let passes = [GpuPass::Forward, GpuPass::PostFx, GpuPass::Ui];
    let times = GpuTimes::from_ticks(&ticks, &passes.map(Pair::from), 1e6);
    let want = [
        (GpuPass::Forward, 10.0),
        (GpuPass::PostFx, 1.0),
        (GpuPass::Ui, 1.0),
    ];
    assert_eq!(times.passes, want);
    assert_eq!(times.total_ms(), 12.0);
}

#[test]
fn the_tick_period_scales_and_a_pass_ending_early_counts_zero() {
    // 10 ticks of 0.1 ms; the SSAO pass ends inside the UI pass queued before it.
    let pairs = [GpuPass::Ui, GpuPass::Ssao].map(Pair::from);
    let times = GpuTimes::from_ticks(&[10, 20, 12, 18], &pairs, 1e5);
    assert_eq!(times.passes, vec![(GpuPass::Ssao, 0.0), (GpuPass::Ui, 1.0)]);
}

#[test]
fn pass_names_are_stable_and_unique() {
    let names: Vec<_> = GpuPass::ALL.iter().map(|p| p.name()).collect();
    assert_eq!(
        names,
        [
            "sky_reflection",
            "shadows",
            "occlusion",
            "depth_prepass",
            "ssao",
            "ssao_blur",
            "ssil",
            "volumetric_fog",
            "forward",
            "surface_cache",
            "surface_cache_rays",
            "surface_cache_screen",
            "ssr",
            "ssr_rays",
            "ssr_transparent_rays",
            "refraction_rays",
            "ssr_pyramids",
            "ssr_resolve",
            "transparent",
            "ribbons",
            "particle_sort",
            "particles",
            "depth_of_field",
            "taa",
            "motion_blur",
            "lens_flare",
            "post_fx",
            "outline",
            "ui",
            "realtime_probes"
        ]
    );
    // `from_ticks` indexes by discriminant: ALL must list the variants in order.
    for (i, pass) in GpuPass::ALL.iter().enumerate() {
        assert_eq!(*pass as usize, i);
    }
}

#[test]
fn a_disabled_timer_hands_out_no_writes() {
    let timer = GpuTimer::disabled();
    timer.begin_frame(false);
    assert!(timer.queries.is_none());
    assert!(timer.writes(GpuPass::Forward).is_none());
    assert!(timer.compute_writes(GpuPass::SkyReflection).is_none());
}
