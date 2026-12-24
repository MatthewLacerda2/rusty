//! `LodLevel` with two cameras in one frame: each reads its own level's tint.

use glam::Vec3;

use super::super::gpu_fixture::near;
use super::tests::TINTS;
use crate::{readback, RenderView, OFFSCREEN_FORMAT};
use rusty_components::{LodGroupComponent, LodLevel};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::{Camera, Scene};

/// Three boxes on one spot, a group over them, `depth` in front of the origin.
fn group_at(scene: &mut Scene, depth: f32) -> Vec<u32> {
    let at = Vec3::new(0.0, 0.0, -depth);
    let ids: Vec<u32> = (0..3)
        .map(|n| {
            let id = create_entity(scene, &format!("Box{n}"), Some(Primitive::Box));
            scene.world.transform_mut(id).unwrap().position = at;
            id
        })
        .collect();
    let group = scene.add_entity("Group".into());
    scene.world.transform_mut(group).unwrap().position = at;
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
    ids
}

/// The main camera 1.5 m from a group, a texture camera 8 m from it, and a UI image of its texture.
fn two_cameras() -> Scene {
    use glam::Vec2;
    use rusty_components::{
        CameraComponent, CanvasComponent, ImageComponent, RectTransformComponent, RenderTarget,
    };
    use rusty_scene::view_mode::ViewMode;
    const SIZE: u32 = 128;
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    // Main camera at the origin, 1.5 m from the group: LOD 0.
    let main = scene.add_entity("Main".into());
    scene.world.set_camera(main, Some(Default::default()));
    group_at(&mut scene, 1.5);
    // Texture camera 8 m away: LOD 2.
    let pip = scene.add_entity("PipCamera".into());
    let comp = CameraComponent {
        target_texture: Some(RenderTarget::new("pip", 64, 64)),
        ..Default::default()
    };
    scene.world.set_camera(pip, Some(comp));
    scene.world.transform_mut(pip).unwrap().position = Vec3::new(0.0, 0.0, 6.5);
    // A UI image on the left half shows the texture.
    let root = scene.add_entity("Canvas".into());
    let canvas = CanvasComponent {
        reference_resolution: Vec2::splat(SIZE as f32),
        ..Default::default()
    };
    scene.world.set_canvas(root, Some(canvas));
    let image = scene.add_entity("PipImage".into());
    let rt = RectTransformComponent {
        anchor_min: Vec2::ZERO,
        anchor_max: Vec2::ZERO,
        pivot: Vec2::ZERO,
        size_delta: Vec2::new(SIZE as f32 / 2.0, SIZE as f32),
        ..RectTransformComponent::default()
    };
    scene.world.set_rect_transform(image, Some(rt));
    let picture = ImageComponent {
        color: glam::Vec4::ONE,
        texture: Some("rt:pip".into()),
        ..Default::default()
    };
    scene.world.set_image(image, Some(picture));
    scene.set_parent(image, Some(root)).expect("canvas exists");
    scene
        .cameras
        .view_modes
        .set(Some(main), ViewMode::LOD_LEVEL);
    scene.cameras.view_modes.set(Some(pip), ViewMode::LOD_LEVEL);

    scene
}

#[test]
fn gpu_lod_level_two_cameras_each_read_their_own_level_in_one_frame() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(
        super::super::gpu_fixture::RES,
        super::super::gpu_fixture::RES,
    ) else {
        return;
    };
    const SIZE: u32 = 128;
    let scene = two_cameras();
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, SIZE, SIZE);
    let out = view.color_target_view().unwrap();
    r.render(
        &mut view,
        &scene,
        &Camera::new(Vec3::ZERO, -90.0, 0.0),
        &out,
        false,
    );
    let px = readback::read_texture_rgba8(
        &r.device,
        &r.queue,
        view.color_target().unwrap(),
        SIZE,
        SIZE,
    );
    let at = |x: u32, y: u32| {
        let i = ((y * SIZE + x) * 4) as usize;
        [px[i], px[i + 1], px[i + 2]]
    };
    near(at(32, 64), TINTS[2], "the texture camera at 8 m: LOD 2");
    near(at(96, 64), TINTS[0], "the main camera at 1.5 m: LOD 0");
}
