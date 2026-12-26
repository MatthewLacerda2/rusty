use glam::{Mat4, Vec3};

use super::select::outline_targets;
use super::tests::{frame, outline_stats, RES};
use crate::lod::{Groups, LodSelection};
use rusty_asset::{JointTransform, SkinData};
use rusty_components::mesh::primitives::generate_sphere;
use rusty_components::{LodGroupComponent, LodLevel, MeshComponent, ShadowCasting};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::{Camera, Scene};

pub(super) fn posed_sphere(pose: Vec3) -> Scene {
    let (vertices, indices) = generate_sphere(0.8, 12, 16);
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
        ..MeshComponent::new("PosedSphere", vertices, indices)
    };
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let id = scene.add_entity("Soldier".to_string());
    scene.world.set_mesh(id, Some(mesh));
    scene.selected_entity_id = Some(id);
    scene
}

pub(super) fn lod_switched() -> (Scene, [u32; 4]) {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let group = scene.add_entity("Prop".to_string());
    let mut child = |name, position, s| {
        let id = create_entity(&mut scene, name, Some(Primitive::Box));
        scene.set_parent(id, Some(group)).unwrap();
        let mut t = scene.world.transform_mut(id).unwrap();
        (t.position, t.scale) = (position, Vec3::splat(s));
        id
    };
    let lod0 = child("Prop_LOD0", Vec3::X * -0.55, 0.8);
    let body = child("Prop_LOD1", Vec3::X * 0.55, 0.8);
    let hat = child("Prop_LOD1_Hat", Vec3::new(0.55, 0.6, 0.0), 0.3);
    let level = |screen_height, renderers| LodLevel {
        screen_height,
        renderers,
        ..Default::default()
    };
    let levels = vec![level(10.0, vec![lod0]), level(0.0, vec![body, hat])];
    let lod = LodGroupComponent {
        levels,
        size: 1.0,
        ..Default::default()
    };
    scene.world.set_lod_group(group, Some(lod));
    (scene, [group, lod0, body, hat])
}

fn centroid_right(r: &mut crate::Renderer, scene: &Scene, tag: &str) -> f32 {
    let (count, centroid, filled) = outline_stats(&frame(r, scene, Vec3::ZERO));
    eprintln!("[outline, {tag}] {count} px, centroid {centroid:?}");
    assert!(count > 20, "{tag}: the selection shows an outline");
    assert!(!filled, "{tag}: the outline is a silhouette, not a fill");
    centroid[0] - RES as f32 / 2.0
}

#[test]
fn gpu_the_outline_follows_a_skinned_pose_and_the_shown_lod() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let posed = centroid_right(&mut r, &posed_sphere(Vec3::X * 0.4), "posed");
    assert!(posed > 5.0, "the outline rings the pose, {posed} px right");
    let rest = centroid_right(&mut r, &posed_sphere(Vec3::ZERO), "rest");
    assert!(rest.abs() < 4.0, "an unposed skin rings its bind pose");

    let (mut scene, [group, lod0, ..]) = lod_switched();
    for (tag, selected) in [("group", group), ("hidden LOD0", lod0)] {
        scene.selected_entity_id = Some(selected);
        let right = centroid_right(&mut r, &scene, tag);
        assert!(
            right > 8.0,
            "{tag}: the outline rings LOD1, {right} px right"
        );
    }
}

#[test]
fn a_lod_selection_outlines_the_level_the_camera_shows() {
    let (scene, [group, lod0, body, hat]) = lod_switched();
    let cam = Camera::new(Vec3::Z * 3.0, -90.0, 0.0);
    let lod = LodSelection::for_camera(&scene, &cam);
    assert_eq!(outline_targets(&scene, group, &lod), vec![body, hat]);
    assert_eq!(outline_targets(&scene, lod0, &lod), vec![body, hat]);
    assert_eq!(outline_targets(&scene, body, &lod), vec![body]);
    assert_eq!(outline_targets(&scene, hat, &lod), vec![hat]);
    let finest = LodSelection::finest(&Groups::of(&scene));
    assert_eq!(outline_targets(&scene, hat, &finest), vec![lod0]);
    assert_eq!(outline_targets(&scene, lod0, &finest), vec![lod0]);
}

#[test]
fn a_shadows_only_selection_rings_nothing() {
    let (mut scene, [_, _, body, _]) = lod_switched();
    let lod = LodSelection::for_camera(&scene, &Camera::new(Vec3::Z * 3.0, -90.0, 0.0));
    assert_eq!(outline_targets(&scene, body, &lod), vec![body]);
    scene.world.mesh_mut(body).unwrap().cast_shadows = ShadowCasting::ShadowsOnly;
    assert_eq!(outline_targets(&scene, body, &lod), Vec::<u32>::new());
}
