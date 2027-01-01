//! A frozen body in a joint or a ragdoll: the two constraints fight, and must settle.

use rusty::components::{JointComponent, JointKind};

use super::*;

/// Hung a metre off the pivot with its height frozen, a body cannot reach the pivot.
#[test]
fn a_joint_pulling_on_a_frozen_axis_settles_and_stays_finite() {
    for kind in JointKind::ALL {
        for frozen in [(Y, NONE), (ALL, NONE), (NONE, ALL), (ALL, ALL)] {
            let mut scene = Scene::new();
            let id = add_body(&mut scene, Vec3::ZERO, Vec3::ONE, frozen);
            let joint = JointComponent {
                kind,
                auto_configure_connected_anchor: false,
                connected_anchor: Vec3::new(0.5, 1.0, 0.0),
                ..Default::default()
            };
            scene.world.set_joint(id, Some(joint));
            let mut physics = PhysicsWorld::from_scene(&scene);
            run(&mut physics, &mut scene, 600);
            let (v, w) = velocity(&scene, id);
            let p = at(&scene, id);
            let what = format!("{kind:?} {frozen:?}: at {p}, v {v}, w {w}");
            assert!(p.is_finite() && p.length() < 3.0, "{what}");
            assert!(
                v.length() < 0.2 && w.length() < 0.5,
                "never settles: {what}"
            );
            if frozen.0.y {
                assert_eq!(p.y, 0.0, "{what}");
            }
        }
    }
}

/// A chain of limbs from a pinned torso, one limb of it frozen mid-air.
#[test]
fn a_chain_with_a_frozen_link_settles() {
    let mut scene = Scene::new();
    let size = Vec3::new(0.2, 0.5, 0.2);
    let mut above = None;
    let mut links = Vec::new();
    for i in 0..5 {
        let frozen = if i == 0 || i == 2 {
            (ALL, ALL)
        } else {
            (NONE, NONE)
        };
        let x = i as f32 * 0.2;
        let id = add_body(&mut scene, Vec3::new(x, -0.6 * i as f32, 0.0), size, frozen);
        // A pendulum with no drag swings for minutes, frozen link or not.
        let mut rb = scene.world.rigidbody_mut(id).unwrap();
        (rb.drag, rb.angular_drag) = (1.0, 1.0);
        drop(rb);
        if let Some(up) = above {
            let joint = JointComponent {
                kind: JointKind::Ball,
                connected_body: Some(up),
                anchor: Vec3::Y * 0.3,
                ..Default::default()
            };
            scene.world.set_joint(id, Some(joint));
        }
        above = Some(id);
        links.push(id);
    }
    let held = at(&scene, links[2]);
    let mut physics = PhysicsWorld::from_scene(&scene);
    run(&mut physics, &mut scene, 1200);
    assert!(at(&scene, links[2]).abs_diff_eq(held, 1e-5));
    for id in links {
        let (v, _) = velocity(&scene, id);
        assert!(v.is_finite() && v.length() < 0.1, "still moving: {v}");
    }
}
