//! What streams: the same pieces on the same ticks, once while the source paces, only the
//! source's level of a stack, and nothing left behind by a close or a cancel.

use glam::Vec3;
use rusty::scene::streaming::Streaming;

use super::{City, FAR, NEAR, STACK};
use crate::demo_replay::load_async::Late;

/// Walks the street a metre a tick and back, noting each tick the loaded set changed on.
fn walk(city: &City) -> Vec<(u32, Vec<String>)> {
    let mut trace: Vec<(u32, Vec<String>)> = Vec::new();
    let path = (0..=60).chain((0..60).rev());
    for (tick, x) in path.enumerate() {
        city.walk_to(Vec3::new(x as f32, 0.0, 5.0));
        city.step(1);
        let loaded = city.loaded();
        if trace.last().is_none_or(|(_, held)| *held != loaded) {
            trace.push((tick as u32, loaded));
        }
    }
    trace
}

#[test]
fn a_walked_path_loads_and_unloads_the_same_pieces_on_the_same_ticks() {
    let first = walk(&City::open("stream_walk_a"));
    let second = walk(&City::open("stream_walk_b"));
    assert_eq!(first, second);
    let held: Vec<&Vec<String>> = first.iter().map(|(_, l)| l).collect();
    assert!(
        held.iter().any(|l| l.contains(&"city_4_0_0.scene".into())),
        "{first:?}"
    );
    assert!(
        held.iter().all(|l| l.len() < 4),
        "the far end is dropped: {first:?}"
    );
    assert!(
        first.len() > 8,
        "pieces came and went on the way: {first:?}"
    );
}

#[test]
fn pacing_between_the_two_ranges_loads_a_piece_once() {
    let city = City::open("stream_pacing");
    // Box 2's box spans x 24.5..25.5: inside NEAR at 19, between NEAR and FAR at 12.
    for x in [19.0, 12.0].into_iter().cycle().take(12) {
        city.walk_to(Vec3::new(x, 0.0, 5.0));
        city.step(6);
        assert!(
            city.loaded().contains(&"city_2_0_0.scene".into()),
            "at {x}: {:?}",
            city.loaded()
        );
    }
    let scenes = city.with(|s| s.loaded.handles().len());
    assert_eq!(scenes, 1 + city.loaded().len(), "one scene per piece");
    let held = city.entity("Box2");
    city.walk_to(Vec3::new(12.0, 0.0, 5.0));
    city.step(6);
    city.walk_to(Vec3::new(19.0, 0.0, 5.0));
    city.step(6);
    assert_eq!(city.entity("Box2"), held, "never loaded again");
    // Past FAR it goes.
    city.walk_to(Vec3::new(5.0, 0.0, 5.0));
    city.step(2);
    assert!(!city.has("Box2"), "FAR is {FAR}, NEAR {NEAR}");
}

#[test]
fn a_stacked_pair_loads_only_the_level_the_source_is_on() {
    let city = City::open("stream_stack");
    city.walk_to(Vec3::new(5.0, 0.0, 5.0));
    city.step(5);
    assert!(city.has("Box0") && !city.has("Deck"), "{:?}", city.loaded());
    city.walk_to(STACK);
    city.step(5);
    assert!(city.has("Deck") && !city.has("Box0"), "{:?}", city.loaded());
}

#[test]
fn closing_unloads_what_it_loaded_and_leaves_the_base_and_other_scenes() {
    let city = City::open("stream_close");
    let extra = city.dir.join("extra.scene").to_string_lossy().into_owned();
    let mut scene = rusty::scene::Scene::new();
    scene.add_entity("Extra".to_string());
    rusty::edit::save_to_file(&scene, &extra).unwrap();
    city.lua(&format!("Scene.Load('{extra}', 'Additive')"));
    city.walk_to(Vec3::new(15.0, 0.0, 5.0));
    city.step(6);
    assert!(city.has("Box1") && city.has("Extra"));
    city.walk_to(Vec3::new(200.0, 0.0, 5.0));
    city.step(2);
    assert!(
        !city.has("Box1") && city.has("Extra"),
        "never unloaded by it"
    );
    city.walk_to(Vec3::new(15.0, 0.0, 5.0));
    city.step(6);
    city.with(Streaming::close).unwrap();
    city.step(1);
    assert!(!city.has("Box0") && !city.has("Box1") && !city.has("Box2"));
    assert!(city.has("Walker") && city.has("Extra"));
    assert!(city.with(|s| Streaming::loaded(s)).is_err(), "closed");
}

#[test]
fn closing_right_after_an_activation_unloads_that_piece_too() {
    let city = City::open("stream_close_fresh");
    city.walk_to(Vec3::new(5.0, 0.0, 5.0));
    while !city.with(|s| Streaming::activated(s)) {
        city.step(1);
    }
    // In the World, and the streamer has not stepped since.
    assert!(city.has("Box0"));
    assert!(city.loaded().contains(&"city_0_0_0.scene".into()));
    city.with(Streaming::close).unwrap();
    city.step(1);
    assert!(!city.has("Box0") && !city.has("Box1"), "left behind");
}

#[test]
fn a_piece_that_leaves_range_before_it_activates_is_cancelled() {
    let city = City::open("stream_cancel");
    city.set_loader(Late::new(8));
    city.walk_to(Vec3::new(5.0, 0.0, 5.0));
    city.step(2);
    let pending = city
        .with(|s| s.loads.pending_op())
        .expect("a piece loading");
    city.walk_to(Vec3::new(200.0, 0.0, 5.0));
    city.step(1);
    let status = city.with(|s| s.loads.status(pending));
    assert_eq!(status.map(|s| s.name()), Some("replaced"));
    city.step(30);
    assert!(
        !city.has("Box0") && !city.has("Box1"),
        "{:?}",
        city.loaded()
    );
    assert!(!city.with(|s| s.loads.has_pending()));
}
