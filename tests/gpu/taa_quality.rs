//! `make taa-quality` runs end to end: the test game generated, two modes rendered at a tiny
//! size, scored and drawn as crops. Its numbers are a signal, so only what holds for any
//! engine is asserted.

use std::io::Seek;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// The verb's own status for a machine without `ffmpeg` or numpy.
const MISSING_TOOLS: i32 = 3;

fn verb(out: &Path, args: &[&str], stdin: Stdio) -> Output {
    let play = Path::new(env!("CARGO_BIN_EXE_play"));
    assert_eq!(
        play.parent(),
        Path::new(env!("CARGO_BIN_EXE_game")).parent()
    );
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/scripts/taa-quality.py");
    let mut command = Command::new("python3");
    command.arg(script).arg("--out").arg(out);
    command.args(["--res", "64x36"]).args(args).stdin(stdin);
    command.arg("--bin-dir").arg(play.parent().unwrap());
    command.output().expect("python3 runs")
}

/// For want of an optional tool or adapter.
fn skipped(run: &Output) -> bool {
    let stderr = String::from_utf8_lossy(&run.stderr);
    if run.status.code() == Some(MISSING_TOOLS) {
        let required = std::env::var_os("RUSTY_REQUIRE_TAA_QUALITY").is_some();
        assert!(!required, "RUSTY_REQUIRE_TAA_QUALITY is set but: {stderr}");
        eprintln!("skipped: {stderr}");
        return true;
    }
    let no_gpu = stderr.contains("no GPU adapter");
    assert!(!(no_gpu && rusty::render::gpu_required()), "{stderr}");
    no_gpu
}

fn scores(view: &Path) -> serde_json::Value {
    let scores = std::fs::read_to_string(view.join("scores.json")).unwrap();
    serde_json::from_str(&scores).unwrap()
}

#[test]
fn the_verb_measures_a_view_of_the_test_game() {
    let out = crate::temp::dir().join("taa");
    let typed = out.with_extension("typed");
    std::fs::write(&typed, "for the caller's shell\n").unwrap();
    let mut typed = std::fs::File::open(typed).unwrap();
    let asked = ["--view", "leaves", "--modes", "none,taa"];
    let run = verb(&out, &asked, typed.try_clone().unwrap().into());
    let stdout = String::from_utf8_lossy(&run.stdout);
    let stderr = String::from_utf8_lossy(&run.stderr);
    if skipped(&run) {
        return;
    }
    assert!(run.status.success(), "{stdout}\n{stderr}");
    assert_eq!(typed.stream_position().unwrap(), 0, "the caller's input");

    let view = out.join("leaves");
    let scores = scores(&view);
    let score = |mode: &str, column: &str| scores["modes"][mode][column].as_f64().unwrap();
    // 0.00 as printed: the deviation of equal f32s rounds.
    assert!(score("none", "flicker") < 0.005, "{stdout}");
    assert_eq!(score("none", "first_psnr"), score("none", "still_psnr"));
    // TAA's first frame after a cut is aliased, its 96th is not.
    let (first, still) = (score("taa", "first_psnr"), score("taa", "still_psnr"));
    assert!(still > first + 1.0, "{stdout}");
    assert!(stdout.contains("mode      | still psnr"), "{stdout}");

    for sheet in ["look_1_most_detail_still", "look_2_most_taa_flicker_still"] {
        // Three crops of 10 by 7, four times enlarged, each in a 6-pixel border.
        let crops = image::open(view.join(format!("{sheet}.png"))).unwrap();
        assert_eq!((crops.width(), crops.height()), (3 * 52, 40), "{sheet}");
    }
    let left = std::fs::read_dir(view.join("taa")).unwrap();
    let left: Vec<_> = left.map(|f| f.unwrap().file_name()).collect();
    assert_eq!(left, ["run"], "the raw frames are deleted");
}

#[test]
fn a_project_with_the_taa_option_off_is_scored_with_taa() {
    let out = crate::temp::dir().join("taa");
    let project = out.with_extension("project");
    let mut game = Command::new(env!("CARGO_BIN_EXE_game"));
    let made = game.args(["taa", "--out"]).arg(&project).output().unwrap();
    assert!(made.status.success(), "{made:?}");
    let file = project.join("project.rusty");
    let mut settings: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    settings["graphics_options"] = serde_json::json!({ "taa": false, "fxaa": false });
    std::fs::write(&file, settings.to_string()).unwrap();
    let on = |view| {
        [
            "--project",
            project.to_str().unwrap(),
            "--view",
            view,
            "--modes",
            "taa",
        ]
    };

    let typo = verb(&out, &on("Entrence"), Stdio::null());
    if skipped(&typo) {
        return;
    }
    let stderr = String::from_utf8_lossy(&typo.stderr);
    assert!(stderr.contains("no entity named 'Entrence'"), "{stderr}");

    let run = verb(&out, &on("leaves"), Stdio::null());
    if skipped(&run) {
        return;
    }
    assert!(run.status.success(), "{run:?}");
    let taa = &scores(&out.join("leaves"))["modes"]["taa"];
    // Without TAA, both would hold still.
    assert_ne!(taa["first_psnr"], taa["still_psnr"], "{taa}");
    assert!(taa["flicker"].as_f64().unwrap() > 0.005, "{taa}");
}
