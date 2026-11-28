//! A shifted World reads the prints the bake took in authored space, bit for bit.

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
