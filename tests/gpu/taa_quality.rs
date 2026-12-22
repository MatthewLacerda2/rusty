//! `make taa-quality` runs end to end: the test game generated, two modes rendered at a tiny
//! size, scored and drawn as crops. The numbers it prints are a signal; what is held here is
//! what must be true of any engine: no anti-aliasing leaves a still view still, and the
//! view's frames are deleted once measured.

use std::path::Path;
use std::process::{Command, Output};

/// The verb's own status for a machine without `ffmpeg` or numpy.
const MISSING_TOOLS: i32 = 3;

fn verb(out: &Path) -> Output {
    let play = Path::new(env!("CARGO_BIN_EXE_play"));
    assert_eq!(
        play.parent(),
        Path::new(env!("CARGO_BIN_EXE_game")).parent()
    );
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join(".github/scripts/taa-quality.py");
    let mut command = Command::new("python3");
    command.arg(script).arg("--out").arg(out);
    command.args(["--res", "64x36", "--view", "leaves", "--modes", "none,taa"]);
    command.arg("--bin-dir").arg(play.parent().unwrap());
    command.output().expect("python3 runs")
}

#[test]
fn the_verb_measures_a_view_of_the_test_game() {
    let out = crate::temp::dir().join("taa");
    let run = verb(&out);
    let stdout = String::from_utf8_lossy(&run.stdout);
    let stderr = String::from_utf8_lossy(&run.stderr);
    if run.status.code() == Some(MISSING_TOOLS) {
        let required = std::env::var_os("RUSTY_REQUIRE_TAA_QUALITY").is_some();
        assert!(!required, "RUSTY_REQUIRE_TAA_QUALITY is set but: {stderr}");
        eprintln!("skipped: {stderr}");
        return;
    }
    if stderr.contains("no GPU adapter") {
        assert!(!rusty::render::gpu_required(), "{stderr}");
        return;
    }
    assert!(run.status.success(), "{stdout}\n{stderr}");

    let view = out.join("leaves");
    let scores = std::fs::read_to_string(view.join("scores.json")).unwrap();
    let scores: serde_json::Value = serde_json::from_str(&scores).unwrap();
    let score = |mode: &str, column: &str| scores["modes"][mode][column].as_f64().unwrap();
    assert_eq!(score("none", "flicker"), 0.0, "{stdout}");
    assert_eq!(score("none", "first_psnr"), score("none", "still_psnr"));
    // Settling is what TAA is for: its first frame after a cut is aliased, its 96th is not.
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
