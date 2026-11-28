//! A floating-origin shift while the head query's flood is mid-search: the rebake that
//! follows restarts the flood at the start and goals where they stand now, so the answer is
//! the one an unshifted World gives, moved by the shift.

use glam::{IVec3, Vec3};

use super::queue::Status;
use super::test_world::{wall, Arena};
use super::{Generator, Measure, Progress, QueryQueue, QuerySpec, RunMode, Test};
use rusty_core::random::Random;
use rusty_physics::PhysicsWorld;

fn level() -> (Arena, u32, QuerySpec) {
    let mut arena = Arena::new(|s| {
        wall(s, (-2.0, -15.0), (-1.0, 12.0));
    });
    let bot = arena.agent(Vec3::new(-12.0, 0.0, 0.0));
    let spec = QuerySpec {
        generator: Generator::Points(vec![Vec3::new(12.0, 0.0, 6.0)]),
        project: 2.0,
        tests: vec![Test {
            measure: Measure::PathExists,
            filter: Some(super::Filter::Wanted),
            score: None,
        }],
    };
    (arena, bot, spec)
}

/// Serves at one node a tick; `shift_after` ticks in, the World shifts and rebakes.
fn answer(shift_after: Option<u32>) -> (Option<super::Item>, Vec3) {
    let (mut arena, bot, spec) = level();
    let (mut queue, mut rng) = (QueryQueue::default(), Random::new(7));
    queue.set_iterations_per_frame(1);
    let progress = Progress::start(&arena.world(), arena.anchor(bot), spec);
    let ticket = queue.request(bot, progress, RunMode::Best, &mut rng);
    let mut by = Vec3::ZERO;
    for tick in 0..100_000 {
        if Some(tick) == shift_after {
            by = arena.scene.shift_origin(IVec3::new(1, 0, 0));
            arena.nav.bake(&arena.scene);
            arena.physics = PhysicsWorld::from_scene(&arena.scene);
            queue.shift_origin(by);
        }
        queue.serve(&arena.nav, &mut rng);
        if let Status::Done(item) = queue.poll(ticket) {
            assert!(tick > shift_after.unwrap_or(0), "the shift came mid-search");
            return (item, by);
        }
    }
    panic!("it finishes");
}

#[test]
fn a_shift_mid_flood_answers_the_unshifted_query_moved_by_it() {
    let (want, _) = answer(None);
    let want = want.expect("reachable round the wall");
    let (got, by) = answer(Some(5));
    assert_eq!(by, Vec3::new(-1024.0, 0.0, 0.0));
    let got = got.expect("still reachable after the shift");
    assert!(
        (got.position - (want.position + by)).length() < 1e-3,
        "{got:?}"
    );
}
