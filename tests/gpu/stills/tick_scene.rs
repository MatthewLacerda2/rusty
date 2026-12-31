//! The stepped still scene, built in code.

use glam::{Mat4, Vec3};

use rusty::asset::anim_data::{AnimationClip, Interpolation, JointTrack, Track};
use rusty::asset::mesh_data::{JointTransform, SkinData};
use rusty::components::{
    AnimatorComponent, CanvasComponent, ImageComponent, MeshComponent, RectTransformComponent,
};
use rusty::scene::Scene;

/// A skinned character whose animator is paused on a clip.
pub(super) fn paused_character(scene: &mut Scene, name: &str) {
    let mut tracks = vec![JointTrack::default()];
    tracks[0].translation = Track {
        times: vec![0.0, 1.0],
        values: vec![Vec3::ZERO, Vec3::X],
        interpolation: Interpolation::Linear,
    };
    let mut clip = AnimationClip {
        name: "Slide".to_string(),
        tracks,
        duration: 0.0,
    };
    clip.recompute_duration();
    let skin = SkinData {
        inverse_bind: vec![Mat4::IDENTITY],
        bind_global: vec![Mat4::IDENTITY],
        local_bind: vec![JointTransform::default()],
        parents: vec![None],
        joint_nodes: vec![0],
        mesh_inverse: Mat4::IDENTITY,
        names: vec!["hand".to_string()],
    };
    let id = scene.add_entity(name.to_string());
    let mesh = MeshComponent {
        bind_palette: vec![Mat4::IDENTITY],
        skin: Some(skin),
        clips: vec![clip],
        ..MeshComponent::new("Asset", Vec::new(), Vec::new())
    };
    scene.world.set_mesh(id, Some(mesh));
    let mut anim = AnimatorComponent::default();
    anim.play("Slide".to_string());
    anim.is_playing = false;
    scene.world.set_animator(id, Some(anim));
    scene.sync_skeleton(id);
}

/// The character and a canvas with one panel.
pub(super) fn still_scene() -> Scene {
    let mut scene = Scene::new();
    paused_character(&mut scene, "Hero");
    let canvas = scene.add_entity("Canvas".to_string());
    let root = Some(CanvasComponent::default());
    scene.world.set_canvas(canvas, root);
    let panel = scene.add_entity("Panel".to_string());
    let rect = RectTransformComponent::default();
    scene.world.set_rect_transform(panel, Some(rect));
    let image = ImageComponent::default();
    scene.world.set_image(panel, Some(image));
    scene.set_parent(panel, Some(canvas)).expect("the canvas");
    scene
}
