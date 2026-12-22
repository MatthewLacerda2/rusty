//! The `Streaming` namespace from Lua: the pieces the Rust walks load, the hysteresis and
//! the stacked pair, `Close`, and each refusal's message, all through the script.

use std::path::PathBuf;

use glam::Vec3;

use super::city::cut;
use super::{City, FAR, NEAR, STACK};

/// The script's project is the working directory (`project::root()`), and a manifest's
/// pieces must lie inside the project, so these worlds are cut under `target/` and opened
/// by that relative path.
fn world_dir(name: &str) -> PathBuf {
    std::env::current_dir()
        .unwrap()
        .join("target/streaming-lua")
        .join(name)
}

/// `Streaming.Open` of the world cut by `world_dir(name)`, by its project-relative path.
fn open_line(name: &str) -> String {
    format!("Streaming.Open('target/streaming-lua/{name}/city.world.json')")
}

/// The refusal a script line raises.
fn refused(city: &City, line: &str) -> String {
    let world = city.harness.world.borrow();
    world.script_manager().eval(line).expect_err("refused")
}

/// The loaded pieces' names, as the script renders them.
fn loaded_by_script(city: &City) -> String {
    city.lua("table.concat(Streaming.GetLoaded(), ',')")
}

#[test]
fn the_script_refuses_what_the_streamer_cannot_hold() {
    let dir = world_dir("refusals");
    cut(&dir);
    let city = City::closed(&dir, "refusals");
    for line in [
        "Streaming.SetRange(1, 2)",
        "Streaming.Close()",
        "Streaming.GetLoaded()",
    ] {
        assert!(refused(&city, line).contains("no world is open"), "{line}");
    }
    let missing = refused(&city, "Streaming.Open('missing.world.json')");
    assert!(missing.contains("missing.world.json"), "{missing}");
    city.lua(&open_line("refusals"));
    assert!(refused(&city, &open_line("refusals")).contains("already open"));
    for (line, why) in [
        ("Streaming.SetRange(2, 2)", "must be greater than"),
        ("Streaming.SetRange(-1, 2)", "0 or more"),
        ("Streaming.SetRange(0/0, 2)", "0 or more"),
        ("Streaming.SetSource(4294967295)", "no entity"),
        ("Streaming.SetSource(nil)", "no entity (nil id)"),
    ] {
        assert!(refused(&city, line).contains(why), "{line}");
    }
}

#[test]
fn a_walked_source_loads_and_unloads_its_pieces_from_the_script() {
    let dir = world_dir("walk");
    cut(&dir);
    let city = City::closed(&dir, "walk");
    city.lua(&open_line("walk"));
    city.step(1);
    city.lua("Streaming.SetSource(Scene.FindEntityByName('Walker'))");
    city.lua(&format!("Streaming.SetRange({NEAR}, {FAR})"));
    city.walk_to(Vec3::new(5.0, 0.0, 5.0));
    city.step(5);
    assert!(city.has("Box0") && loaded_by_script(&city).contains("city_0_0_0.scene"));
    city.walk_to(Vec3::new(200.0, 0.0, 5.0));
    city.step(2);
    assert!(!city.has("Box0"), "{}", loaded_by_script(&city));
    assert!(
        !loaded_by_script(&city).contains("city_"),
        "no piece is held"
    );
}

#[test]
fn pacing_between_the_two_ranges_loads_a_piece_once() {
    let dir = world_dir("pacing");
    cut(&dir);
    let city = City::closed(&dir, "pacing");
    city.lua(&open_line("pacing"));
    city.step(1);
    city.lua("Streaming.SetSource(Scene.FindEntityByName('Walker'))");
    city.lua(&format!("Streaming.SetRange({NEAR}, {FAR})"));
    // Box2 spans x 24.5..25.5: inside NEAR at 19, between NEAR and FAR at 12.
    city.walk_to(Vec3::new(19.0, 0.0, 5.0));
    city.step(6);
    let held = city.lua("Scene.FindEntityByName('Box2')");
    assert!(loaded_by_script(&city).contains("city_2_0_0.scene"));
    city.walk_to(Vec3::new(12.0, 0.0, 5.0));
    city.step(6);
    city.walk_to(Vec3::new(19.0, 0.0, 5.0));
    city.step(6);
    assert_eq!(
        city.lua("Scene.FindEntityByName('Box2')"),
        held,
        "never loaded again"
    );
}

#[test]
fn a_stacked_pair_and_close_leave_the_base_and_the_walker() {
    let dir = world_dir("stack");
    cut(&dir);
    let city = City::closed(&dir, "stack");
    city.lua(&open_line("stack"));
    city.step(1);
    city.lua("Streaming.SetSource(Scene.FindEntityByName('Walker'))");
    city.lua(&format!("Streaming.SetRange({NEAR}, {FAR})"));
    city.walk_to(Vec3::new(5.0, 0.0, 5.0));
    city.step(5);
    assert!(
        city.has("Box0") && !city.has("Deck"),
        "{}",
        loaded_by_script(&city)
    );
    city.walk_to(STACK);
    city.step(5);
    assert!(
        city.has("Deck") && !city.has("Box0"),
        "{}",
        loaded_by_script(&city)
    );
    city.lua("Streaming.Close()");
    city.step(1);
    assert!(!city.has("Deck") && !city.has("Box0"));
    assert!(city.has("Walker"), "the base stays");
    assert!(refused(&city, "Streaming.GetLoaded()").contains("no world is open"));
}
