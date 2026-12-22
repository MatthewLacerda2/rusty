//! The source and what `open` and the ranges refuse, and the source going away or the World
//! moving under it.

use glam::{IVec3, Vec3};
use rusty::scene::streaming::Streaming;

use super::city::cut;
use super::City;

#[test]
fn open_and_the_ranges_refuse_what_they_cannot_hold() {
    let dir = crate::temp::dir().join("stream_refusals");
    cut(&dir);
    let city = City::closed(&dir, "refusals");
    let refusal = |r: Result<(), String>| r.expect_err("refused");
    let open = |manifest| city.with(|s| Streaming::open(s, &dir, manifest));
    assert!(refusal(open("missing.world.json")).contains("missing.world.json"));
    let closed = refusal(city.with(|s| Streaming::set_range(s, 1.0, 2.0)));
    assert!(closed.contains("no world is open"), "{closed}");
    assert!(city.with(Streaming::close).is_err());
    open("city.world.json").unwrap();
    assert!(refusal(open("city.world.json")).contains("already open"));
    for (load, unload) in [(2.0, 2.0), (3.0, 1.0), (-1.0, 2.0), (f32::NAN, 2.0)] {
        refusal(city.with(|s| Streaming::set_range(s, load, unload)));
    }
    refusal(city.with(|s| Streaming::set_source(s, u32::MAX)));

    let mut edit = rusty::scene::Scene::new();
    let why = refusal(Streaming::open(&mut edit, &dir, "city.world.json"));
    assert!(why.contains("only in Play"), "{why}");
}

#[test]
fn a_destroyed_source_holds_what_is_loaded_until_another_is_set() {
    let city = City::open("stream_source_gone");
    city.walk_to(Vec3::new(5.0, 0.0, 5.0));
    city.step(5);
    let held = city.loaded();
    assert!(!held.is_empty());
    city.lua("Scene.DestroyEntity(Scene.FindEntityByName('Walker'))");
    city.step(10);
    assert_eq!(city.loaded(), held);
    assert_eq!(city.with(|s| s.loads.streaming.source()), None);
    city.lua("local w = Scene.CreateEntity('Walker'); Transform.SetPosition(w, 45, 0, 5)");
    let walker = city.entity("Walker");
    city.with(|s| Streaming::set_source(s, walker)).unwrap();
    city.step(8);
    assert!(city.has("Box4") && !city.has("Box0"), "{:?}", city.loaded());
}

#[test]
fn a_shifted_world_streams_the_same_pieces() {
    let city = City::open("stream_shift");
    city.walk_to(Vec3::new(25.0, 0.0, 5.0));
    city.step(8);
    let held = city.loaded();
    assert!(!held.is_empty());
    // As `systems::origin` shifts: the World moves, the pieces' boxes do not.
    let steps = IVec3::new(3, 0, 0);
    city.with(|s| s.shift_origin(steps));
    city.step(8);
    assert_eq!(city.loaded(), held);
    city.walk_to(Vec3::new(45.0, 0.0, 5.0) - city.with(|s| s.loaded.origin.offset_f32()));
    city.step(8);
    assert!(city.has("Box4"), "{:?}", city.loaded());
}

#[test]
fn a_single_load_of_another_scene_closes_the_world_and_drops_its_queued_pieces() {
    let city = City::open("stream_single");
    let other = city.dir.join("other.scene").to_string_lossy().into_owned();
    let mut scene = rusty::scene::Scene::new();
    scene.add_entity("Other".to_string());
    rusty::edit::save_to_file(&scene, &other).unwrap();
    city.walk_to(Vec3::new(5.0, 0.0, 5.0));
    city.step(1);
    assert!(city.with(|s| s.loads.has_pending()), "a piece is queued");
    city.lua(&format!("Scene.Load('{other}')"));
    city.step(10);
    assert!(city.has("Other") && !city.has("Box0"));
    assert!(!city.with(|s| s.loads.streaming.is_open() || s.loads.has_pending()));
}

#[test]
fn a_piece_a_script_unloaded_comes_back_while_it_is_wanted() {
    let city = City::open("stream_script_unload");
    city.walk_to(Vec3::new(5.0, 0.0, 5.0));
    city.step(5);
    let base = city.with(|s| Streaming::loaded(s)).unwrap()[0].clone();
    city.lua(&format!("Scene.Unload('{base}')"));
    city.step(1);
    city.step(5);
    assert!(city.has("Box0"), "{:?}", city.loaded());
}

#[test]
fn a_base_that_fails_to_load_closes_the_world() {
    let dir = crate::temp::dir().join("stream_bad_base");
    cut(&dir);
    std::fs::write(dir.join("city_base.scene"), "{ not a scene").unwrap();
    let city = City::closed(&dir, "bad_base");
    city.with(|s| Streaming::open(s, &dir, "city.world.json"))
        .unwrap();
    city.step(3);
    assert!(!city.with(|s| s.loads.streaming.is_open()));
}
