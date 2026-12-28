use glam::{Quat, Vec3};

use super::fixture::{body, floor, prism, Floor, DT};
use crate::PhysicsWorld;
use rusty_components::ColliderShape;
use rusty_scene::Scene;

/// `games/topple`'s vase: twelve sides, 0.15 m in radius, 0.45 m tall.
const VASE: (usize, f32, f32) = (12, 0.15, 0.45);

fn asleep(world: &PhysicsWorld, id: u32) -> bool {
    world.bodies[world.id_to_body[&id]].is_sleeping()
}

/// Steps for `seconds`; what each of `ids` did wrong for a body that should have stayed put.
fn unrest(scene: &mut Scene, ids: &[u32], seconds: f32) -> Vec<String> {
    let pose = |scene: &Scene, id| {
        let t = scene.world.transform(id).unwrap();
        (t.position, t.rotation * Vec3::Y)
    };
    let start: Vec<_> = ids.iter().map(|&id| pose(scene, id)).collect();
    let mut tilt = vec![0.0f32; ids.len()];
    let mut world = PhysicsWorld::from_scene(scene);
    for _ in 0..(seconds / DT) as usize {
        world.step(scene, DT);
        for (tilt, (&id, from)) in tilt.iter_mut().zip(ids.iter().zip(&start)) {
            *tilt = tilt.max(pose(scene, id).1.angle_between(from.1).to_degrees());
        }
    }
    (ids.iter().zip(&start).zip(&tilt))
        .filter_map(|((&id, from), tilt)| {
            let (moved, awake) = (pose(scene, id).0.distance(from.0), !asleep(&world, id));
            (awake || moved > 2e-3 || *tilt > 0.3)
                .then(|| format!("{from:?}: awake {awake}, moved {moved} m, tilted {tilt}°"))
        })
        .collect()
}

#[test]
fn a_vase_falls_asleep_where_it_was_put() {
    for ground in [Floor::Box, Floor::Crate, Floor::Plane] {
        for sides in [VASE.0, 32] {
            let mut scene = Scene::new();
            floor(&mut scene, ground);
            let vases: Vec<u32> = (0..5)
                .map(|i| Vec3::new(-0.8 + 0.37 * i as f32, VASE.2 / 2.0, 0.0))
                .map(|at| prism(&mut scene, (sides, VASE.1, VASE.2), at, Quat::IDENTITY))
                .collect();
            let broken = unrest(&mut scene, &vases, 3.0);
            assert!(
                broken.is_empty(),
                "{sides} sides on {ground:?}: {broken:#?}"
            );
        }
    }
}

#[test]
fn hulls_and_boxes_rest_on_a_many_sided_hull() {
    for turn in [0.0, 0.1, 0.4] {
        let mut scene = Scene::new();
        floor(&mut scene, Floor::Box);
        let table = (12, 0.5, 0.4);
        let at = |x, y| Vec3::new(x, y, 0.0);
        let turned = Quat::from_rotation_y(turn);
        let mut ids = vec![prism(&mut scene, table, at(0.0, 0.2), Quat::IDENTITY)];
        ids.push(prism(&mut scene, VASE, at(0.0, 0.625), turned));
        ids.push(prism(&mut scene, VASE, at(0.0, 1.075), Quat::IDENTITY));
        let size = Vec3::splat(0.1);
        for x in [-0.4, 0.4] {
            let still = Vec3::ZERO;
            let cube = ColliderShape::Box { size };
            ids.push(body(&mut scene, cube, turned, at(x, 0.45), still, still));
        }
        let broken = unrest(&mut scene, &ids, 4.0);
        assert!(broken.is_empty(), "turned {turn}: {broken:#?}");
    }
}

/// Which way a vase's own up points four seconds after it is let go, leaning by `degrees`.
fn let_go_leaning(degrees: f32) -> Vec3 {
    let mut scene = Scene::new();
    floor(&mut scene, Floor::Box);
    let lean = Quat::from_rotation_z(degrees.to_radians());
    // Up from the corner it leans on, at the radius on the falling side.
    let centre = -(lean * Vec3::new(-VASE.1, -VASE.2 / 2.0, 0.0));
    let id = prism(&mut scene, VASE, Vec3::Y * centre.y, lean);
    let mut world = PhysicsWorld::from_scene(&scene);
    for _ in 0..240 {
        world.step(&mut scene, DT);
    }
    let rotation = scene.world.transform(id).unwrap().rotation;
    rotation * Vec3::Y
}

#[test]
fn a_vase_falls_only_past_its_balance() {
    // The centre stands over the corner at atan(0.15 / 0.225), 33.7°.
    let (short, past) = (let_go_leaning(28.0).y, let_go_leaning(39.0).y);
    assert!(short > 0.999, "it never stood back up: up {short}");
    assert!(past < 0.1, "it never fell: up {past}");
}

#[test]
fn the_same_fall_lands_on_the_same_bits() {
    let bits = |_| let_go_leaning(39.0).to_array().map(f32::to_bits);
    assert_eq!(bits(0), bits(1));
}

/// How far a squat hull runs down a slope in a second.
fn slide(degrees: f32) -> f32 {
    let mut scene = Scene::new();
    let slope = Quat::from_rotation_z(-degrees.to_radians());
    let (size, still) = (Vec3::new(40.0, 1.0, 40.0), Vec3::ZERO);
    let ramp = ColliderShape::Box { size };
    let ramp = body(
        &mut scene,
        ramp,
        slope,
        slope * Vec3::Y * -0.5,
        still,
        still,
    );
    scene.world.set_static(ramp, true);
    let start = slope * Vec3::Y * 0.05;
    let id = prism(&mut scene, (12, 0.3, 0.1), start, slope);
    let mut world = PhysicsWorld::from_scene(&scene);
    for _ in 0..60 {
        world.step(&mut scene, DT);
    }
    let t = scene.world.transform(id).unwrap();
    assert!(
        (t.rotation * Vec3::Y).dot(slope * Vec3::Y) > 0.999,
        "tumbled"
    );
    (t.position - start).dot(slope * Vec3::X)
}

#[test]
fn a_hull_holds_on_a_gentle_slope_and_slides_down_a_steep_one() {
    let (gentle, steep) = (slide(15.0), slide(50.0));
    assert!(gentle.abs() < 0.01, "slid {gentle} m down 15°");
    assert!(steep > 1.0, "slid only {steep} m down 50°");
}
