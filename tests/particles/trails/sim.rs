use glam::Vec3;
use rusty::components::particle::{CollisionResponse, EmitShape, SimulationSpace};
use rusty::core::curve::Range;

use super::{play, state, thrown};

#[test]
fn a_bouncing_particles_trail_follows_it_and_fades_after_it_dies() {
    let (mut game, scene, id) = play(thrown(1.0), 1);
    let mut seen = vec![Vec3::ZERO];
    for _ in 0..20 {
        crate::play::run(&mut game, 1);
        let (at, paths) = state(&scene, id);
        seen.push(at[0]);
        assert_eq!(paths[0][0], at[0], "the head is on its particle");
        let recorded = paths[0][1..].iter().rev().copied();
        let want = &seen[seen.len() - (paths[0].len() - 1)..];
        assert_eq!(recorded.collect::<Vec<_>>(), want, "the path it took");
    }
    let low = seen.iter().map(|p| p.y).fold(0.0, f32::min);
    assert!(low < -0.8 && seen[20].y > low + 0.2, "it bounced: {seen:?}");
    crate::play::run(&mut game, 12);
    let (at, paths) = state(&scene, id);
    assert!(at.is_empty(), "the particle died");
    assert!(paths[0].len() > 2, "and its trail did not: {paths:?}");
    crate::play::run(&mut game, 20);
    assert!(state(&scene, id).1.is_empty(), "until its points fade");
}

#[test]
fn the_same_seed_records_the_same_points_and_off_leaves_the_particles_alone() {
    let run = |ratio: f32| {
        let mut e = thrown(ratio);
        e.shape = EmitShape::Sphere { radius: 0.3 };
        e.spread = 0.5;
        e.rate = 120.0;
        e.speed = Range::new(2.0, 6.0);
        let (mut game, scene, id) = play(e, 4);
        crate::play::run(&mut game, 40);
        state(&scene, id)
    };
    let with = run(0.5);
    assert!(with.1.len() > 4, "{}", with.1.len());
    assert_eq!(with, run(0.5));
    let off = run(0.0);
    assert!(off.1.is_empty());
    assert_eq!(off.0, with.0, "trails move and draw nothing of the sim's");
}

#[test]
fn a_local_emitters_trail_moves_with_it_and_a_shift_moves_it() {
    let mut e = thrown(1.0);
    e.collision = CollisionResponse::None;
    e.simulation_space = SimulationSpace::Local;
    let (mut game, scene, id) = play(e, 1);
    crate::play::run(&mut game, 5);
    let before = state(&scene, id).1;
    scene
        .borrow_mut()
        .world
        .transform_mut(id)
        .unwrap()
        .position
        .x = 3.0;
    crate::play::run(&mut game, 1);
    let carried = state(&scene, id).1;
    let tail = |paths: &[Vec<Vec3>]| *paths[0].last().unwrap();
    assert!((tail(&carried) - tail(&before) - Vec3::X * 3.0).length() < 1e-4);
    let by = scene.borrow_mut().shift_origin(glam::IVec3::X);
    assert_eq!(tail(&state(&scene, id).1), tail(&carried) + by);
}
