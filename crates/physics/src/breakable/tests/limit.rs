//! How long the pieces stay, and how many.

use super::*;

/// What the tick's tail would destroy.
fn doomed(scene: &mut Scene) -> Vec<u32> {
    scene.take_pending_destroys()
}

fn many(scene: &mut Scene, wholes: usize) -> Vec<u32> {
    let mut out = Vec::new();
    for n in 0..wholes {
        let (whole, _) = halved(scene, Vec3::new(n as f32 * 3.0, 5.0, 0.0));
        out.extend(break_whole(scene, None, whole, None).unwrap().pieces);
    }
    out
}

#[test]
fn a_piece_goes_after_its_lifetime_in_ticks_and_never_at_zero() {
    let mut scene = Scene::new();
    scene.set_playing(true);
    let (brief, gone) = halved(&mut scene, Vec3::ZERO);
    set(&mut scene, brief, |b| b.lifetime = 0.5);
    let (kept, _) = halved(&mut scene, Vec3::X * 5.0);
    set(&mut scene, kept, |b| b.lifetime = 0.0);
    for whole in [brief, kept] {
        break_whole(&mut scene, None, whole, None).unwrap();
    }
    for tick in 1..30 {
        age_pieces(&mut scene);
        assert!(doomed(&mut scene).is_empty(), "tick {tick}");
    }
    age_pieces(&mut scene);
    assert_eq!(doomed(&mut scene), gone);
}

#[test]
fn past_the_limit_settled_pieces_go_first_then_the_oldest() {
    let mut scene = Scene::new();
    scene.set_playing(true);
    let pieces = many(&mut scene, MAX_PIECES / 2);
    assert!(doomed(&mut scene).is_empty(), "{MAX_PIECES} may live");
    age_pieces(&mut scene);
    for (n, &id) in pieces.iter().enumerate() {
        let still = n == 200 || n == 201;
        scene.world.rigidbody_mut(id).unwrap().velocity.y = if still { 0.0 } else { -1.0 };
    }
    many(&mut scene, 1);
    assert_eq!(doomed(&mut scene), pieces[200..202], "the settled pair");
    // Those two went; the next pair takes the oldest in the air.
    scene.set_playing(false);
    for &id in &pieces[200..202] {
        scene.destroy_entity(id);
    }
    scene.set_playing(true);
    many(&mut scene, 1);
    assert_eq!(doomed(&mut scene), pieces[..2]);
}

#[test]
fn a_loose_piece_lands_and_sleeps_as_settled() {
    let mut scene = Scene::new();
    floor(&mut scene);
    let (whole, pieces) = halved(&mut scene, Vec3::Y);
    let mut physics = PhysicsWorld::from_scene(&scene);
    break_whole(&mut scene, Some(&physics), whole, None).unwrap();
    let still = |scene: &Scene| {
        let rest = |&id: &u32| scene.world.rigidbody(id).unwrap().velocity == Vec3::ZERO;
        pieces.iter().all(rest)
    };
    physics.step(&mut scene, DT);
    assert!(!still(&scene), "falling");
    for _ in 0..240 {
        physics.step(&mut scene, DT);
    }
    assert!(still(&scene));
    let y = scene.world.world_position(pieces[0]).y;
    assert!((y - 0.5).abs() < 0.02, "on the floor: {y}");
}
