//! The lines follow what the camera draws: its LOD level and its skinned pose.

use glam::{Mat4, Vec3};

use super::fixture::{frame, sphere, RES};
use rusty_asset::{JointTransform, SkinData};
use rusty_components::mesh::primitives::generate_sphere;
use rusty_components::{LodGroupComponent, LodLevel, MeshComponent};
use rusty_scene::Scene;

fn at(depth: f32) -> Vec3 {
    Vec3::new(0.0, 0.0, -depth)
}

fn camera(scene: &mut Scene) -> u32 {
    let cam = scene.add_entity("Camera".into());
    scene.world.set_camera(cam, Some(Default::default()));
    cam
}

#[test]
fn gpu_a_coarser_lod_level_has_fewer_lined_pixels() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let cuts = ((18, 24), (4, 6));
    // The group's screen height there, 0.35, is under its first level's 0.5: the coarse one.
    let mut grouped = Scene::new();
    grouped.skybox_path = String::new();
    let cam = camera(&mut grouped);
    let fine = sphere(&mut grouped, at(2.5), 0.5, cuts.0);
    let coarse = sphere(&mut grouped, at(2.5), 0.5, cuts.1);
    let group = grouped.add_entity("Group".into());
    let levels = [(0.5, fine), (0.0, coarse)];
    let levels = levels
        .map(|(screen_height, id)| LodLevel {
            screen_height,
            renderers: vec![id],
            ..Default::default()
        })
        .to_vec();
    let lod = LodGroupComponent {
        levels,
        size: 1.0,
        ..Default::default()
    };
    grouped.world.set_lod_group(group, Some(lod));
    grouped.world.transform_mut(group).unwrap().position = at(2.5);
    let drawn = frame(&mut r, &mut grouped, Some(cam), "Wireframe");

    let mut alone = Scene::new();
    alone.skybox_path = String::new();
    let cam = camera(&mut alone);
    sphere(&mut alone, at(2.5), 0.5, cuts.0);
    let finest = frame(&mut r, &mut alone, Some(cam), "Wireframe");

    let (coarse, fine) = (drawn.whites().len(), finest.whites().len());
    assert!(coarse > 20, "the coarse level has lines: {coarse}");
    assert!(coarse * 2 < fine, "{coarse} lined pixels vs {fine}");
}

fn skinned(scene: &mut Scene, pose: Vec3) -> u32 {
    let (vertices, indices) = generate_sphere(0.4, 6, 8);
    let skin = SkinData {
        inverse_bind: vec![Mat4::IDENTITY],
        bind_global: vec![Mat4::IDENTITY],
        local_bind: vec![JointTransform::default()],
        parents: vec![None],
        joint_nodes: vec![0],
        mesh_inverse: Mat4::IDENTITY,
        names: vec!["root".into()],
    };
    let mesh = MeshComponent {
        bind_palette: skin.bind_palette(),
        skin: Some(skin),
        pose_palette: vec![Mat4::from_translation(pose)],
        ..MeshComponent::new("SkinnedWire", vertices, indices)
    };
    let id = scene.add_entity("Soldier".into());
    scene.world.set_mesh(id, Some(mesh));
    scene.world.transform_mut(id).unwrap().position = at(3.0);
    id
}

fn mean_x(lines: &[(u32, u32)]) -> f32 {
    lines.iter().map(|p| p.0 as f32).sum::<f32>() / lines.len() as f32
}

#[test]
fn gpu_a_skinned_meshs_lines_follow_its_pose() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut at_rest = Scene::new();
    at_rest.skybox_path = String::new();
    let cam = camera(&mut at_rest);
    skinned(&mut at_rest, Vec3::ZERO);
    let rest = frame(&mut r, &mut at_rest, Some(cam), "Wireframe").whites();
    let mut moved = Scene::new();
    moved.skybox_path = String::new();
    let cam = camera(&mut moved);
    skinned(&mut moved, Vec3::new(0.8, 0.0, 0.0));
    let shifted = frame(&mut r, &mut moved, Some(cam), "Wireframe").whites();
    assert!(rest.len() > 20 && shifted.len() > 20);
    let by = mean_x(&shifted) - mean_x(&rest);
    // 0.8 m at 3 m seen through the default 45 degrees: 64 * 0.8 / (2 * 3 * tan 22.5) = 20.6 px.
    assert!((by - 20.6).abs() < 3.0, "the lines moved {by} px");
}
