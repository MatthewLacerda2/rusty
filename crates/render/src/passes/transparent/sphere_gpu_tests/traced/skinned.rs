//! A skinned mesh of glass is where its pose puts it.

use glam::Vec3;

use super::super::camera;
use super::{between_walls, Shown, SIDE};
use crate::frustum::gpu_tests::skinned_sphere;
use rusty_components::MaterialComponent;

#[test]
fn gpu_a_skinned_glass_traces_over_its_pose_and_not_out_of_view() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let mut scene = between_walls(true);
    let ball = scene.find_entity_by_name("Ball").unwrap();
    scene.world.set_active(ball, false);
    let id = scene.add_entity("Skinned".to_owned());
    let far = Vec3::new(500.0, 0.0, 0.0);
    scene.world.transform_mut(id).unwrap().position = far;
    let worn = MaterialComponent::new("ball".to_owned());
    scene.world.set_material(id, Some(worn));
    scene.world.set_mesh(id, Some(skinned_sphere(Vec3::ZERO)));
    let mut shown = Shown::new(&r);
    shown.draw(&mut r, &scene, &camera());
    assert_eq!(shown.texels, 0, "out of view");

    scene.world.mesh_mut(id).unwrap().pose_palette = skinned_sphere(-far).pose_palette;
    shown.draw(&mut r, &scene, &camera());
    let all = u64::from((SIDE / 2).pow(2));
    let over = all / 8..all * 3 / 4;
    eprintln!("[refraction] skinned: {} of {all}", shown.texels);
    assert!(over.contains(&shown.texels), "{} of {all}", shown.texels);
}
