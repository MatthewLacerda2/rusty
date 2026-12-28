use glam::{Quat, Vec3};

use super::*;
use rusty_components::{ColliderComponent, ColliderShape, RigidBodyComponent};
use rusty_scene::create::{default_collider, default_rigidbody};

mod limit;

const DT: f32 = 1.0 / 60.0;

fn solid(size: Vec3) -> Option<ColliderComponent> {
    Some(ColliderComponent {
        shape: ColliderShape::Box { size },
        ..default_collider()
    })
}

fn body(mass: f32) -> Option<RigidBodyComponent> {
    Some(RigidBodyComponent {
        mass,
        ..default_rigidbody()
    })
}

/// A 1 m box at `at` in two halves along x, left then right, with nothing pushing them.
fn halved(scene: &mut Scene, at: Vec3) -> (u32, [u32; 2]) {
    let whole = scene.add_entity("Whole".into());
    scene.world.transform_mut(whole).unwrap().position = at;
    scene.world.set_collider(whole, solid(Vec3::ONE));
    let quiet = BreakableComponent {
        impulse: 0.0,
        ..Default::default()
    };
    scene.world.set_breakable(whole, Some(quiet));
    let half = |scene: &mut Scene, x: f32| {
        let id = scene.add_entity("Half".into());
        scene.set_parent(id, Some(whole)).unwrap();
        scene.world.transform_mut(id).unwrap().position = Vec3::X * x;
        scene
            .world
            .set_collider(id, solid(Vec3::new(0.5, 1.0, 1.0)));
        scene.world.set_rigidbody(id, body(0.5));
        scene.world.set_active(id, false);
        id
    };
    let pieces = [half(scene, -0.25), half(scene, 0.25)];
    scene.update_all_colliders();
    (whole, pieces)
}

fn floor(scene: &mut Scene) {
    let id = scene.add_entity("Floor".into());
    scene.world.transform_mut(id).unwrap().position.y = -0.5;
    scene
        .world
        .set_collider(id, solid(Vec3::new(40.0, 1.0, 40.0)));
    scene.world.set_static(id, true);
}

fn set(scene: &mut Scene, id: u32, f: impl FnOnce(&mut BreakableComponent)) {
    f(&mut scene.world.breakable_mut(id).unwrap());
}

#[test]
fn pieces_leave_in_place_with_the_wholes_motion_and_the_whole_goes_off() {
    let mut scene = Scene::new();
    let (whole, pieces) = halved(&mut scene, Vec3::Y * 5.0);
    scene.world.set_static(pieces[0], true);
    {
        let mut t = scene.world.transform_mut(whole).unwrap();
        t.rotation = Quat::from_rotation_y(1.0);
        t.scale = Vec3::splat(2.0);
    }
    scene.world.set_rigidbody(
        whole,
        Some(RigidBodyComponent {
            velocity: Vec3::X * 3.0,
            angular_velocity: Vec3::Y * 2.0,
            ..default_rigidbody()
        }),
    );
    let pose = |s: &Scene, id: u32| s.world.local_to_world(id);
    let before = pieces.map(|p| pose(&scene, p));
    let physics = PhysicsWorld::from_scene(&scene);
    let broken = break_whole(&mut scene, Some(&physics), whole, None).unwrap();
    assert_eq!((broken.id, broken.pieces), (whole, pieces.to_vec()));
    for (piece, was) in pieces.into_iter().zip(before) {
        assert!(pose(&scene, piece).abs_diff_eq(was, 1e-5));
        assert!(scene.world.is_active_in_hierarchy(piece) && !scene.world.is_static(piece));
        assert_eq!(scene.world.parent_id(piece), None);
        let rb = scene.world.rigidbody(piece).unwrap();
        let arm = was.w_axis.truncate() - Vec3::Y * 5.0;
        let wanted = Vec3::X * 3.0 + (Vec3::Y * 2.0).cross(arm);
        assert!(rb.velocity.abs_diff_eq(wanted, 1e-4), "{}", rb.velocity);
        assert_eq!(rb.angular_velocity, Vec3::Y * 2.0);
        assert_eq!(scene.world.breakable(piece).unwrap().loose, Some(0));
    }
    let w = &scene.world;
    assert!(!w.has_rigidbody(whole) && !w.collider(whole).unwrap().active);
    assert!(break_whole(&mut scene, None, whole, None).is_none());
}

#[test]
fn the_impulse_pushes_out_from_the_point_and_falls_with_distance() {
    let mut scene = Scene::new();
    let (whole, [left, right]) = halved(&mut scene, Vec3::ZERO);
    set(&mut scene, whole, |b| b.impulse = 4.0);
    break_whole(&mut scene, None, whole, Some(Vec3::X * 0.5)).unwrap();
    let v = |id: u32| scene.world.rigidbody(id).unwrap().velocity;
    assert!(v(right).x < v(left).x && v(left).x < 0.0, "both away");
    let far = 4.0 * (1.0 - 0.75 / 3f32.sqrt());
    assert!((v(left).x + far).abs() < 1e-4, "{}", v(left));
    // The nearer piece, 0.25 m off, leaves faster.
    let near = 4.0 * (1.0 - 0.25 / 3f32.sqrt());
    assert!((v(right).x + near).abs() < 1e-4, "{}", v(right));
}

fn dropped(threshold: f32) -> (Scene, Option<(usize, Broken)>) {
    let mut scene = Scene::new();
    floor(&mut scene);
    let (whole, _) = halved(&mut scene, Vec3::Y * 2.5);
    scene.world.set_rigidbody(whole, body(1.0));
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
    for piece in broken.pieces {
        let fall = scene.world.rigidbody(piece).unwrap().velocity.y;
        assert!((-6.6..-5.9).contains(&fall), "{fall}");
    }
    assert!(dropped(8.0).1.is_none(), "a softer landing holds");
    assert!(dropped(0.0).1.is_none(), "0 never breaks");
}

#[test]
fn an_inactive_whole_holds_and_one_with_no_pieces_says_so() {
    let mut scene = Scene::new();
    let (whole, _) = halved(&mut scene, Vec3::ZERO);
    scene.world.set_active(whole, false);
    assert!(break_whole(&mut scene, None, whole, None).is_none());
    assert!(!scene.world.breakable(whole).unwrap().broken);
    let bare = scene.add_entity("Bare 3210".into());
    assert!(break_whole(&mut scene, None, bare, None).is_none());
    scene.world.set_breakable(bare, Some(Default::default()));
    assert!(break_whole(&mut scene, None, bare, None).is_none());
    let key = format!("breakable {bare} Bare 3210");
    assert!(rusty_scene::rehydrate::warned_of(&key));
}
