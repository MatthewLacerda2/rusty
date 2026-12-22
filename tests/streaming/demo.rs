//! A demo across a walk replays: the pieces come and go on the same ticks whatever moment the
//! replaying loader finishes at, because the recorded ready ticks are an input.

use glam::Vec3;
use rusty::dev::demo::{self, Demo, Destination, Replayer};

use super::city::cut;
use super::City;
use crate::demo_replay::load_async::Late;

fn walk(city: &City) -> Vec<Vec<String>> {
    (0..=50)
        .map(|x| {
            city.walk_to(Vec3::new(x as f32, 0.0, 5.0));
            city.step(2);
            city.loaded()
        })
        .collect()
}

#[test]
fn a_demo_of_a_streamed_walk_replays_the_same_pieces_on_the_same_ticks() {
    let dir = crate::temp::dir().join("stream_demo");
    cut(&dir);
    let path = dir.join("walk.demo");
    let mut city = City::unplayed(&dir, "record");
    demo::record(
        &mut city.harness.world.borrow_mut(),
        Destination::File(path.clone()),
    );
    city.set_loader(Late::new(3));
    city.step(1);
    city.start();
    let recorded = walk(&city);
    assert!(recorded.iter().any(|l| !l.is_empty()), "{recorded:?}");
    demo::conclude(&mut city.harness);
    drop(city);

    // Opening, the source and the ranges are host calls a demo does not carry, so the replay
    // makes them itself, on the same ticks.
    let replay = City::unplayed(&dir, "replay");
    let demo = Demo::read(&path).unwrap();
    demo::prepare(&mut replay.harness.world.borrow_mut(), demo).unwrap();
    replay.set_loader(Late::new(20));
    let mut replay = replay;
    replay.step(1);
    replay.start();
    let replayed = walk(&replay);
    assert_eq!(replayed, recorded);
    let mut world = replay.harness.world.borrow_mut();
    let verdict = world.tap_mut::<Replayer>().unwrap().verdict().clone();
    assert_eq!(verdict.diverged, None, "{verdict:?}");
}
