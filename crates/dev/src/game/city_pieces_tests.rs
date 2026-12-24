//! The city's `pieces` parameter: a cut city writes the manifest the streamer loads, with
//! each piece's stand-in; an uncut one writes neither. Generating a game moves the working
//! directory, so each test runs alone (`alone!`).

use std::path::Path;

use rusty_core::project::Access;
use rusty_scene::streaming::WorldManifest;

use super::{find, games_dir, generate, Params};
use crate::scenario;

fn city(out: &Path, args: &[&str]) {
    let game = find(&games_dir(), "city").unwrap();
    let params = Params::parse(args.iter().copied()).unwrap();
    generate(&game, out, &params).unwrap();
}

#[test]
fn the_city_with_pieces_writes_a_manifest_the_streamer_loads() {
    rusty_test_support::alone!(|| {
        let out = rusty_test_support::temp::dir().join("city_pieces");
        city(&out, &["size=200", "objects=400", "pieces=64"]);
        let manifest = WorldManifest::load(&out, "assets/scenes/city.world.json")
            .expect("the manifest the streamer opens loads");
        assert_eq!(manifest.base, "city_base.scene");
        assert!(
            !manifest.pieces.is_empty(),
            "a 200 m city cut at 64 m has pieces"
        );
        // Every piece shows a static mesh (`load` reads the files).
        let bare: Vec<_> = (manifest.pieces.iter())
            .filter(|p| p.stand_in.is_none())
            .collect();
        assert!(bare.is_empty(), "{bare:?}");
        let boot = std::fs::read_to_string(out.join("assets/scenes/city_boot.scene")).unwrap();
        assert!(boot.contains("assets/scripts/walk.lua"), "{boot}");
        assert!(out.join("assets/scenes/city_above.scene").exists());
    });
}

#[test]
fn the_city_without_pieces_writes_no_manifest_or_boot_scene() {
    rusty_test_support::alone!(|| {
        let out = rusty_test_support::temp::dir().join("city_one_scene");
        city(&out, &["size=200", "objects=400"]);
        assert!(!out.join("assets/scenes/city.world.json").exists());
        assert!(!out.join("assets/scenes/city_boot.scene").exists());
        assert!(!out.join("assets/scenes/city_above.scene").exists());
        assert_eq!(stand_in_files(&out), 0);
    });
}

fn stand_in_files(out: &Path) -> usize {
    let scenes = std::fs::read_dir(out.join("assets/scenes")).unwrap();
    let names = scenes.map(|e| e.unwrap().file_name().to_string_lossy().into_owned());
    names.filter(|n| n.ends_with(".hlod")).count()
}

#[test]
fn a_city_cut_with_stand_ins_off_lists_none() {
    rusty_test_support::alone!(|| {
        let out = rusty_test_support::temp::dir().join("city_no_stand_ins");
        city(
            &out,
            &["size=200", "objects=400", "pieces=64", "stand_ins=false"],
        );
        let manifest = WorldManifest::load(&out, "assets/scenes/city.world.json").unwrap();
        assert!(manifest.pieces.iter().all(|p| p.stand_in.is_none()));
        assert_eq!(stand_in_files(&out), 0);
    });
}

#[test]
fn a_walk_speed_is_saved_only_when_asked_for() {
    rusty_test_support::alone!(|| {
        let out = rusty_test_support::temp::dir().join("city_walk_speed");
        let scene = |args: &[&str]| {
            city(&out, args);
            std::fs::read_to_string(out.join("assets/scenes/city.scene")).unwrap()
        };
        assert!(!scene(&["size=200", "objects=400"]).contains("walk.lua"));
        assert!(scene(&["size=200", "objects=400", "walk=12"]).contains("walk.lua"));
    });
}

/// As `game --test` runs a scenario, from `scene`.
fn play(out: &Path, scene: &str, scenario: &Path) {
    let opened = rusty_core::project::open(out, Access::Run).unwrap();
    let dir = out.join("cache/test/run");
    let settings = opened.settings.clone();
    // lint: allow(test-user-workspace) the workspace is the game generated under temp
    let run = scenario::run(scenario, &dir, scene, settings, Default::default()).unwrap();
    assert!(run.passed, "see {}", run.results_path.display());
}

#[test]
fn gpu_the_streamed_city_draws_stand_ins_down_the_street_and_from_above() {
    rusty_test_support::alone!(|| {
        let out = rusty_test_support::temp::dir().join("city_stand_ins_drawn");
        // 400 m, so the walk leaves pieces out of range ahead.
        city(&out, &["objects=1000", "pieces=64"]);
        let checks = out.join("scenarios/streamed.lua");
        play(&out, "assets/scenes/city_boot.scene", &checks);

        let above = out.join("above.lua");
        std::fs::write(&above, ABOVE).unwrap();
        play(&out, "assets/scenes/city_above.scene", &above);
    });
}

const ABOVE: &str = r#"
Harness.Step(5)
local x, y, z = Transform.GetPosition(Scene.FindEntityByName("Walker"))
Harness.Step(200)
local _, _, after = Transform.GetPosition(Scene.FindEntityByName("Walker"))
Harness.Expect(after == z, "the walker stands: " .. z .. " then " .. after)
local views = Scene.GetChildren(Scene.FindEntityByName("Viewpoints"))
Harness.Expect(not Scene.IsActiveInHierarchy(views[1]), "the street camera is off")
Harness.Screenshot("cache/test/shots/above.png")
local drawn = Debug.Stats({ window = 1 }).stand_ins.last
Harness.Expect(drawn > 0, "the pieces out of range draw their stand-ins: " .. drawn)
"#;
