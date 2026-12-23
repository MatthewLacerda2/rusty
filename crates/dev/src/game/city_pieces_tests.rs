//! The city's `pieces` parameter: a city cut for streaming writes the manifest the world
//! streamer loads, and a city without it writes no manifest or boot scene. Generating a game
//! opens its project, which moves the working directory, so each test runs alone (`alone!`).

use std::path::Path;

use rusty_scene::streaming::WorldManifest;

use super::{find, games_dir, generate, Params};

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
        let boot = std::fs::read_to_string(out.join("assets/scenes/city_boot.scene")).unwrap();
        assert!(boot.contains("assets/scripts/walk.lua"), "{boot}");
    });
}

#[test]
fn the_city_without_pieces_writes_no_manifest_or_boot_scene() {
    rusty_test_support::alone!(|| {
        let out = rusty_test_support::temp::dir().join("city_one_scene");
        city(&out, &["size=200", "objects=400"]);
        assert!(!out.join("assets/scenes/city.world.json").exists());
        assert!(!out.join("assets/scenes/city_boot.scene").exists());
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
