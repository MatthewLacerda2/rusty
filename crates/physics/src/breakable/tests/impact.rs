use super::*;

fn dropped(threshold: f32) -> (Scene, Option<(usize, Broken)>) {
    falling(threshold, Vec3::ZERO)
}

/// Off the world's origin, so a lever arm measured from it shows.
fn falling(threshold: f32, spin: Vec3) -> (Scene, Option<(usize, Broken)>) {
    let mut scene = Scene::new();
    floor(&mut scene);
    let (whole, _) = halved(&mut scene, Vec3::new(8.0, 2.5, 0.0));
    let body = RigidBodyComponent {
        angular_velocity: spin,
        ..default_rigidbody()
    };
    scene.world.set_rigidbody(whole, Some(body));
    set(&mut scene, whole, |b| b.impact_threshold = threshold);
    let mut physics = PhysicsWorld::from_scene(&scene);
    for tick in 0..90 {
        let mut events = physics.step(&mut scene, DT);
        if let Some(broken) = events.broken.pop() {
            assert!(!events.collisions.entered.is_empty(), "the impact's tick");
            return (scene, Some((tick, broken)));
        }
    }
    (scene, None)
}

#[test]
fn an_impact_over_the_threshold_breaks_with_the_speed_it_fell_at() {
    // 2 m of fall is 6.26 m/s, so 6.26 N·s on 1 kg.
    let (scene, broken) = dropped(5.0);
    let (_, broken) = broken.expect("breaks on landing");
    assert!(broken.point.y.abs() < 0.05, "{}", broken.point);
    for &piece in &broken.pieces {
        let y = scene.world.world_position(piece).y;
        assert!((y - 0.5).abs() < 0.1, "it fell with the whole: {y}");
        let fall = scene.world.rigidbody(piece).unwrap().velocity.y;
        assert!((-6.6..-5.9).contains(&fall), "{fall}");
    }
    assert!(dropped(8.0).1.is_none(), "a softer landing holds");
    assert!(dropped(0.0).1.is_none(), "0 never breaks");
}

#[test]
fn a_spinning_whole_lands_its_spin_on_the_pieces_about_its_own_centre() {
    let (scene, broken) = falling(1.0, Vec3::new(0.0, 4.0, 0.0));
    for piece in broken.expect("breaks on landing").1.pieces {
        let rb = scene.world.rigidbody(piece).unwrap();
        // 0.25 m from the centre at 4 rad/s.
        let across = rb.velocity.with_y(0.0).length();
        assert!((0.9..1.1).contains(&across), "{}", rb.velocity);
    }
}

#[test]
fn a_piece_switched_on_starts_from_where_its_whole_carried_it() {
    let mut scene = Scene::new();
    let (whole, [left, _]) = halved(&mut scene, Vec3::ZERO);
    scene.world.set_rigidbody(whole, body(1.0));
    let mut physics = PhysicsWorld::from_scene(&scene);
    for _ in 0..30 {
        physics.step(&mut scene, DT);
    }
    let under = |s: &Scene| s.world.world_position(left) - s.world.world_position(whole);
    assert!(under(&scene).abs_diff_eq(Vec3::X * -0.25, 1e-5));
    let was = scene.world.world_position(left);
    break_whole(&mut scene, Some(&physics), whole, None).unwrap();
    physics.step(&mut scene, DT);
    let moved = scene.world.world_position(left) - was;
    assert!(
        (-0.12..-0.07).contains(&moved.y),
        "one tick at 5 m/s: {moved}"
    );
}
