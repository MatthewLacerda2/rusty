use super::*;
use rusty_render::{GpuPass, GpuTimes, RenderCounters};

#[test]
fn stats_table_has_frames_metrics_and_systems() {
    let mut stats = FrameStats::default();
    stats.frames = 2;
    stats.record("draw_calls", 7.0);
    stats.record_system("tick_nav", 0.25);
    let lua = mlua::Lua::new();
    lua.globals()
        .set("s", to_lua(&lua, &stats).unwrap())
        .unwrap();
    let got: (u64, f64, f64) = lua
        .load("return s.frames, s.draw_calls.max, s.systems.tick_nav.last")
        .eval()
        .unwrap();
    assert_eq!(got, (2, 7.0, 0.25));
}

#[test]
fn each_camera_s_occlusion_reaches_lua_as_the_newest_frame_left_it() {
    use rusty_core::frame_stats::{CullWhy, OcclusionCamera};
    let camera = |camera, ran, why, saved| OcclusionCamera {
        camera,
        ran,
        why,
        triangles: 9,
        saved,
    };
    let mut stats = FrameStats::default();
    let mut frame = |cameras: Vec<OcclusionCamera>| {
        let occlusion_cameras = cameras;
        let frame = RenderedFrame {
            occlusion_cameras,
            ..Default::default()
        };
        record_render(&mut stats, &frame);
    };
    frame(vec![camera(Some(1), true, CullWhy::Trial, None)]);
    frame(vec![
        camera(None, true, CullWhy::HidesEnough, Some(7)),
        camera(Some(4), false, CullWhy::FewObjects, None),
    ]);
    let lua = mlua::Lua::new();
    for stats in [&stats, &stats.window(60)] {
        let table = to_lua(&lua, stats).unwrap();
        lua.globals().set("s", table).unwrap();
        let said = "local a, b = s.occlusion_cameras[1], s.occlusion_cameras[2]
            return #s.occlusion_cameras == 2 and a.camera == nil and a.ran
                and a.why == 'HidesEnough' and a.saved == 7 and a.triangles == 9
                and b.camera == 4 and not b.ran and b.why == 'FewObjects' and b.saved == nil";
        assert!(lua.load(said).eval::<bool>().unwrap());
    }
    let json = stats.to_json(true);
    assert_eq!(json["occlusion_cameras"][1]["why"], "FewObjects");
    let replayed = stats.to_json(false);
    assert!(replayed.get("occlusion_cameras").is_none(), "not a result");
}

#[test]
fn budgets_come_back_sorted_by_metric() {
    let lua = mlua::Lua::new();
    let t: mlua::Table = lua
        .load("return { update_ms = 4, draw_calls = 2000, entities = 50 }")
        .eval()
        .unwrap();
    let names: Vec<String> = budgets_from_lua(t)
        .unwrap()
        .into_iter()
        .map(|b| b.0)
        .collect();
    assert_eq!(names, ["draw_calls", "entities", "update_ms"]);
}

#[test]
fn render_counters_fold_in_with_the_renderer_time() {
    let mut stats = FrameStats::default();
    let counters = RenderCounters {
        draw_calls: 3,
        ..Default::default()
    };
    let frame = RenderedFrame {
        counters,
        occlusion_cameras: Vec::new(),
        video_memory: None,
        cpu_ms: 1.5,
        stages: Vec::new(),
        level_change: false,
        gpu: None,
    };
    record_render(&mut stats, &frame);
    assert_eq!(stats.get("draw_calls").map(|s| s.max), Some(3.0));
    assert_eq!(stats.get("renderer_ms").map(|s| s.last), Some(1.5));
    assert!(stats.get("gpu_ms").is_none() && stats.gpu_passes.is_empty());
    let lua = mlua::Lua::new();
    let t = to_lua(&lua, &stats).unwrap();
    assert!(t.get::<mlua::Value>("gpu_ms").unwrap().is_nil());
    assert!(t.get::<mlua::Value>("gpu_passes").unwrap().is_nil());
    assert!(stats.to_json(true).get("gpu_passes").is_none());
}

#[test]
fn gpu_times_fold_in_as_a_total_and_per_pass() {
    let mut stats = FrameStats::default();
    let passes = vec![(GpuPass::Shadows, 0.5), (GpuPass::Forward, 2.0)];
    let frame = RenderedFrame {
        gpu: Some(GpuTimes {
            frame: 1,
            passes,
            other_ms: 0.0,
            between_submits_ms: 0.0,
            ..Default::default()
        }),
        ..Default::default()
    };
    record_render(&mut stats, &frame);
    assert_eq!(stats.get("gpu_ms").map(|s| s.last), Some(2.5));
    let lua = mlua::Lua::new();
    lua.globals()
        .set("s", to_lua(&lua, &stats).unwrap())
        .unwrap();
    let got: (f64, f64) = lua
        .load("return s.gpu_passes.shadows.last, s.gpu_passes.forward.avg")
        .eval()
        .unwrap();
    assert_eq!(got, (0.5, 2.0));
    assert!(stats.to_json(false).get("gpu_passes").is_none());
    assert!(stats.to_json(true)["gpu_passes"]["forward"].is_object());
}
