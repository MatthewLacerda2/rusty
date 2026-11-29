//! A shifted World reads the prints the bake took in authored space: bit for bit, or through
//! the print a shift or a join re-based (`Rebased`).

use glam::{IVec3, Quat, Vec3};

use super::gather::fingerprint;
use crate::test_levels::block;
use crate::Scene;

#[test]
fn a_rotated_child_of_a_far_static_keeps_its_authored_print_once_shifted() {
    let mut scene = Scene::new();
    let mut children = Vec::new();
    for k in 0..200 {
        let k = k as f32;
        let at = Vec3::new(30_000.0 + k * 0.37, 0.0, 7.3 * k);
        let root = block(&mut scene, "Root", at, at + Vec3::ONE);
        scene.world.transform_mut(root).unwrap().rotation = Quat::from_rotation_y(k * 0.731);
        let child = block(&mut scene, "Child", Vec3::ZERO, Vec3::ONE);
        scene.set_parent(child, Some(root)).unwrap();
        let local = Vec3::new(13.7 - k * 0.21, 1.1, -21.3 + k * 0.1);
        scene.world.transform_mut(child).unwrap().position = local;
        children.push(child);
    }
    let authored: Vec<_> = children.iter().map(|&c| fingerprint(&scene, c)).collect();
    assert!(authored.iter().all(Option::is_some));
    scene.shift_origin(IVec3::new(29, 0, 0));
    let shifted: Vec<_> = children.iter().map(|&c| fingerprint(&scene, c)).collect();
    let moved = (authored.iter().zip(&shifted))
        .filter(|(a, s)| a != s)
        .count();
    assert_eq!(
        moved, 0,
        "children whose print changed with the shift alone"
    );
}

/// Fifty statics near authored zero, some of them children, in a new scene.
fn near_zero(scene: &mut Scene) -> Vec<u32> {
    let mut ids = Vec::new();
    for k in 0..50 {
        let at = Vec3::new(0.113 * k as f32, 0.0, -0.071 * k as f32);
        ids.push(block(scene, "Near", at, at + Vec3::ONE));
        if k % 5 == 0 {
            let child = block(scene, "Child", Vec3::ZERO, Vec3::ONE);
            scene.set_parent(child, Some(ids[ids.len() - 1])).unwrap();
            scene.world.transform_mut(child).unwrap().position = Vec3::new(0.37, 0.1, 0.0);
            ids.push(child);
        }
    }
    ids
}

fn prints(scene: &Scene, ids: &[u32]) -> Vec<Option<u64>> {
    ids.iter().map(|&id| fingerprint(scene, id)).collect()
}

#[test]
fn statics_near_zero_keep_their_print_through_shifts_there_and_back() {
    let mut scene = Scene::new();
    let ids = near_zero(&mut scene);
    let baked = prints(&scene, &ids);
    let at = |scene: &Scene| -> Vec<Vec3> {
        let each = ids
            .iter()
            .map(|&id| scene.world.transform(id).unwrap().position);
        each.collect()
    };
    let authored = at(&scene);
    for steps in [
        IVec3::new(29, 0, -5),
        IVec3::new(3, 0, 7),
        IVec3::new(-40, 0, 1),
    ] {
        scene.shift_origin(steps);
        assert_eq!(prints(&scene, &ids), baked, "after {steps}");
    }
    scene.shift_origin(-scene.loaded.origin.steps());
    assert_ne!(at(&scene), authored, "the trip drops low bits");
    assert_eq!(prints(&scene, &ids), baked, "back at zero");
    // A root that really moved reads as moved.
    scene.world.transform_mut(ids[0]).unwrap().position.x += 0.5;
    assert_ne!(fingerprint(&scene, ids[0]), baked[0]);
}

#[test]
fn a_static_near_zero_joining_a_shifted_world_keeps_its_authored_print() {
    let mut reference = Scene::new();
    let at_zero = near_zero(&mut reference);
    let baked = prints(&reference, &at_zero);
    let mut scene = Scene::new();
    scene.shift_origin(IVec3::new(29, 0, 0));
    let ids = near_zero(&mut scene);
    let roots: Vec<u32> = ids
        .iter()
        .copied()
        .filter(|&id| scene.world.parent_id(id).is_none())
        .collect();
    scene.join_shifted(&roots);
    assert!(!scene.loaded.prints.is_empty(), "some roots lost bits");
    assert_eq!(prints(&scene, &ids), baked);
}
