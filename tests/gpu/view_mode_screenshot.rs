//! A `play` scenario shoots one view in a debug view mode before and after a change and
//! diffs the two: only what changed moves, and the mode skips the post stack.

use image::RgbaImage;
use rusty::dev::harness::Harness;

const SCENARIO: &str = r#"
Harness.Step(1)
local cam = Scene.CreateEntity("ShotCam")
Scene.AddComponent(cam, "Camera")
Camera.SetRenderOrder(cam, -100)
local ball = Scene.CreateEntity("Ball", "Sphere")
Transform.SetPosition(ball, 0, 1, -3)
Material.SetColor(ball, {0.8, 0.2, 0.2})
Camera.SetPosition(0, 1, 0)
Camera.SetYaw(-90)
Harness.Screenshot(OUT .. "shaded.png")
Camera.SetViewMode(nil, "Albedo")
Harness.Expect(Camera.GetViewMode(cam) == "Albedo", "nil names the main camera")
Harness.Screenshot(OUT .. "before.png")
Harness.Screenshot(OUT .. "again.png")
Material.SetColor(ball, {0.2, 0.2, 0.8})
Harness.Screenshot(OUT .. "after.png")
Harness.Expect(not pcall(Camera.SetViewMode, nil, "Wireframe"), "an unknown mode")
"#;

fn diff(x: &RgbaImage, y: &RgbaImage) -> f64 {
    let pairs = x.as_raw().iter().zip(y.as_raw());
    let sum: u64 = pairs.map(|(a, b)| a.abs_diff(*b) as u64).sum();
    sum as f64 / x.as_raw().len() as f64
}

#[test]
fn a_scenario_diffs_one_view_mode_before_and_after_a_change() {
    let out = crate::temp::dir().join(format!("rusty_view_mode_{}", std::process::id()));
    std::fs::create_dir_all(&out).unwrap();
    let scenario = out.join("modes.lua");
    let prefix = format!(
        "local OUT = {:?}\n",
        rusty::core::paths::to_slash(&out) + "/"
    );
    std::fs::write(&scenario, prefix + SCENARIO).unwrap();
    let mut harness = Harness::new(&out, rusty::edit::default_scene::BOT_SCRIPT);
    harness.set_size(96, 64);
    let report = rusty::dev::scenario::run_file(harness, &scenario).expect("the scenario runs");
    assert!(report.passed, "see {}", report.results_path.display());
    if !out.join("before.png").exists() {
        assert!(
            !rusty::render::gpu_required(),
            "RUSTY_REQUIRE_GPU=1 but no adapter"
        );
        return;
    }
    let shot = |name: &str| image::open(out.join(name)).expect("decodes").to_rgba8();
    let (before, after) = (shot("before.png"), shot("after.png"));
    assert_eq!(
        diff(&before, &shot("again.png")),
        0.0,
        "a still view shoots the same"
    );
    assert!(diff(&before, &after) > 1.0, "the recolour shows in Albedo");
    assert!(
        diff(&before, &shot("shaded.png")) > 1.0,
        "Albedo is not the lit frame"
    );
    let centre = |img: &RgbaImage| img.get_pixel(48, 32).0;
    let want = [0.8f32, 0.2, 0.2].map(|c| (rusty::core::color::linear_to_srgb(c) * 255.0) as i32);
    let got = centre(&before);
    // 3 of 255: holds on lavapipe; not yet run on a desktop GPU.
    let close = (0..3).all(|k| (got[k] as i32 - want[k]).abs() <= 3);
    assert!(
        close,
        "the ball's albedo, unexposed and ungraded: {got:?} vs {want:?}"
    );
    let _ = std::fs::remove_dir_all(out);
}
