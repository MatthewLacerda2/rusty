//! Which stand-ins show: on every tick of a walk and its replay, through a Close and a load
//! over the world, one shows exactly while its piece is not in the World.

use std::sync::Arc;

use glam::Vec3;
use rusty::dev::demo::{self, Demo, Destination};
use rusty::scene::streaming::Streaming;
use rusty::scene::Scene;

use super::city::{cut, BOXES};
use super::{bake, City};
use crate::demo_replay::load_async::Late;

/// The one entity of the piece a stand-in is of, by the piece's file.
fn piece_of(file: &str) -> String {
    let cell = file.rsplit('/').next().unwrap();
    match (0..BOXES.len()).find(|i| cell == format!("city_{i}_0_0.scene")) {
        Some(i) => format!("Box{i}"),
        None => "Deck".to_string(),
    }
}

/// Each stand-in's piece, by its entity, and whether it shows.
fn shown(scene: &Scene) -> Vec<(String, bool)> {
    let files = scene.loads.streaming.stand_ins().expect("a world is open");
    let names = files.iter().map(|f| piece_of(&f.piece));
    names.zip(Streaming::stand_ins_shown(scene)).collect()
}

pub fn one_of_the_two(scene: &Scene) -> Result<(), String> {
    let all = shown(scene);
    if all.len() != BOXES.len() + 1 {
        return Err(format!("{all:?}"));
    }
    match (all.iter()).find(|(name, shown)| scene.find_entity_by_name(name).is_some() == *shown) {
        Some((name, shown)) => Err(format!("{name}'s stand-in shows: {shown}")),
        None => Ok(()),
    }
}

fn baked(tag: &str) -> std::path::PathBuf {
    let dir = crate::temp::dir().join(tag);
    cut(&dir);
    bake(&dir);
    dir
}

/// In past every box and out again, a metre a tick.
fn walk(city: &City) -> Vec<Vec<(String, bool)>> {
    let path = (-20..=70).chain((-20..70).rev());
    path.map(|x| {
        city.walk_to(Vec3::new(x as f32, 0.0, 5.0));
        city.step(1);
        city.with(|s| one_of_the_two(s))
            .unwrap_or_else(|why| panic!("at {x}: {why}"));
        city.with(|s| shown(s))
    })
    .collect()
}

#[test]
fn a_walk_shows_a_stand_in_on_exactly_the_ticks_its_piece_is_out() {
    let mut city = City::closed(&baked("stand_ins_walk"), "walk");
    city.start();
    city.set_loader(Late::new(2));
    let trace = walk(&city);
    for name in (0..BOXES.len()).map(|i| format!("Box{i}")) {
        let out = |t: &[(String, bool)]| t.contains(&(name.clone(), true));
        let turns = trace.windows(2).filter(|w| out(&w[0]) != out(&w[1]));
        assert_eq!(
            turns.count(),
            4,
            "{name} came and went, walking in and back"
        );
    }
}

#[test]
fn nothing_shows_before_the_base_is_in_or_after_the_world_closes() {
    let dir = baked("stand_ins_close");
    let mut city = City::closed(&dir, "close");
    city.with(|s| Streaming::open(s, &dir, "city.world.json"))
        .unwrap();
    assert!(city.with(|s| shown(s)).iter().all(|(_, shown)| !shown));
    let first = city.with(|s| Arc::clone(s.loads.streaming.stand_ins().unwrap()));
    city.step(1);
    assert!(city.with(|s| shown(s)).iter().all(|(_, shown)| *shown));
    city.with(Streaming::close).unwrap();
    assert!(city.with(|s| s.loads.streaming.stand_ins().is_none()));
    assert!(city.with(|s| Streaming::stand_ins_shown(s)).is_empty());
    city.start();
    let second = city.with(|s| Arc::clone(s.loads.streaming.stand_ins().unwrap()));
    assert!(first == second && !Arc::ptr_eq(&first, &second));
}

#[test]
fn a_piece_a_script_loads_hides_its_stand_in_and_a_load_over_the_world_ends_them() {
    let mut city = City::closed(&baked("stand_ins_script"), "script");
    city.start();
    let piece = city.with(|s| s.loads.streaming.stand_ins().unwrap()[0].piece.clone());
    city.lua(&format!("Scene.Load('{piece}', 'Additive')"));
    city.step(2);
    assert!(city.has(&piece_of(&piece)));
    city.with(|s| one_of_the_two(s)).unwrap();
    city.lua(&format!(
        "Scene.Load('{}/city_base.scene')",
        city.dir.display()
    ));
    city.step(2);
    assert!(city.with(|s| s.loads.streaming.stand_ins().is_none()));
}

#[test]
fn a_replay_shows_the_same_stand_ins_on_the_same_ticks() {
    let dir = baked("stand_ins_demo");
    let path = dir.join("walk.demo");
    let run = |city: &mut City, late| {
        city.set_loader(Late::new(late));
        city.step(1);
        city.start();
        walk(city)
    };
    let mut city = City::unplayed(&dir, "record");
    let to = Destination::File(path.clone());
    demo::record(&mut city.harness.world.borrow_mut(), to);
    let recorded = run(&mut city, 3);
    demo::conclude(&mut city.harness);
    drop(city);
    let mut replay = City::unplayed(&dir, "replay");
    let demo = Demo::read(&path).unwrap();
    demo::prepare(&mut replay.harness.world.borrow_mut(), demo).unwrap();
    assert_eq!(run(&mut replay, 20), recorded);
}
