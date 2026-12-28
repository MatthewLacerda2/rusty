use super::*;

/// The pieces' velocities when a whole on a lift climbing at 5 m/s is broken by a hit.
fn off_a_lift(lift_body: Option<RigidBodyComponent>, parented: bool) -> Vec<Vec3> {
    let mut scene = Scene::new();
    let (whole, pieces) = halved(&mut scene, Vec3::X * 3.0);
    let mover = if parented {
        let lift = scene.add_entity("Lift".into());
        scene.world.set_rigidbody(lift, lift_body);
        scene.set_parent(whole, Some(lift)).unwrap();
        lift
    } else {
        whole
    };
    let mut physics = PhysicsWorld::from_scene(&scene);
    for _ in 0..5 {
        scene.world.transform_mut(mover).unwrap().position.y += 5.0 * DT;
        physics.step(&mut scene, DT);
    }
    break_whole(&mut scene, Some(&physics), whole, None).unwrap();
    let velocity = |p: &u32| scene.world.rigidbody(*p).unwrap().velocity;
    pieces.iter().map(velocity).collect()
}

#[test]
fn a_whole_moved_by_a_kinematic_body_gives_its_pieces_that_motion() {
    let kinematic = RigidBodyComponent {
        is_kinematic: true,
        ..default_rigidbody()
    };
    let cases = [
        ("a kinematic lift", off_a_lift(Some(kinematic), true)),
        ("a lift with no body", off_a_lift(None, true)),
        ("its own Transform", off_a_lift(None, false)),
    ];
    for (carrier, velocities) in cases {
        for v in velocities {
            assert!(v.abs_diff_eq(Vec3::Y * 5.0, 0.01), "{carrier}: {v}");
        }
    }
}
