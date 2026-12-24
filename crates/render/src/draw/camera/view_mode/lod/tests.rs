use glam::Vec3;

use super::super::gpu_fixture::{near, shot, wall};

use rusty_components::{LodGroupComponent, LodLevel, MaterialComponent};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

/// `LodLevel`'s tints per level, and a mesh in no LOD Group (`docs/api/Camera.md`).
pub(super) const TINTS: [[u8; 3]; 3] = [[240, 240, 240], [70, 200, 70], [70, 110, 240]];
pub(super) const NO_GROUP: [u8; 3] = [128, 128, 128];

/// The wall with two more boxes on its spot and a three-level group over them, at `depth`.
fn three_levels(depth: f32) -> (Scene, u32) {
    let (mut scene, cam) = wall();
    let wall_id = scene.find_entity_by_name("Wall").unwrap();
    let (position, scale) = {
        let t = scene.world.transform(wall_id).unwrap();
        (t.position, t.scale)
    };
    let mut ids = vec![wall_id];
    for n in 1..3 {
        let id = create_entity(&mut scene, &format!("Wall{n}"), Some(Primitive::Box));
        scene
            .world
            .set_material(id, Some(MaterialComponent::new("Wall")));
        ids.push(id);
    }
    for &id in &ids {
        let mut t = scene.world.transform_mut(id).unwrap();
        (t.position, t.scale) = (position, scale);
    }
    let group = scene.add_entity("Group".into());
    let levels = [0.5, 0.2, 0.0]
        .into_iter()
        .zip(&ids)
        .map(|(screen_height, &r)| LodLevel {
            screen_height,
            renderers: vec![r],
            ..Default::default()
        })
        .collect();
    scene.world.set_lod_group(
        group,
        Some(LodGroupComponent {
            levels,
            size: 1.0,
            ..Default::default()
        }),
    );
    place(&mut scene, group, &ids, depth);
    (scene, cam)
}

fn place(scene: &mut Scene, group: u32, ids: &[u32], depth: f32) {
    scene.world.transform_mut(group).unwrap().position = Vec3::new(0.0, 0.0, -depth);
    for &id in ids {
        scene.world.transform_mut(id).unwrap().position.z = -depth;
    }
}

#[test]
fn gpu_lod_level_each_level_reads_its_own_tint_at_three_distances() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(
        super::super::gpu_fixture::RES,
        super::super::gpu_fixture::RES,
    ) else {
        return;
    };
    for (level, depth) in [1.0_f32, 3.0, 8.0].into_iter().enumerate() {
        let (mut scene, cam) = three_levels(depth);
        near(
            shot(&mut r, &mut scene, Some(cam), "LodLevel"),
            TINTS[level],
            &format!("level {level} at {depth} m"),
        );
    }
}

#[test]
fn gpu_lod_level_a_mesh_in_no_group_reads_grey() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(
        super::super::gpu_fixture::RES,
        super::super::gpu_fixture::RES,
    ) else {
        return;
    };
    let (mut scene, cam) = wall();
    near(
        shot(&mut r, &mut scene, Some(cam), "LodLevel"),
        NO_GROUP,
        "no LOD Group",
    );
}

#[test]
fn gpu_lod_level_shaded_again_gives_the_picture_from_before() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(
        super::super::gpu_fixture::RES,
        super::super::gpu_fixture::RES,
    ) else {
        return;
    };
    let (mut scene, cam) = three_levels(3.0);
    let before = shot(&mut r, &mut scene, Some(cam), "Shaded");
    let tinted = shot(&mut r, &mut scene, Some(cam), "LodLevel");
    assert_eq!(tinted, TINTS[1], "the mode is on");
    let after = shot(&mut r, &mut scene, Some(cam), "Shaded");
    assert_eq!(after, before, "Shaded again matches the first Shaded frame");
}
