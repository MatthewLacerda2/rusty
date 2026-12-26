use glam::{Quat, Vec3};

use crate::{RenderCounters, RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::{LodGroupComponent, LodLevel};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::{Camera, Scene};

fn group(cull: [f32; 2]) -> Scene {
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let sun =
        rusty_scene::create::create_live_light(&mut scene, "Sun", Primitive::DirectionalLight);
    scene.world.transform_mut(sun).unwrap().rotation = Quat::from_rotation_x(-1.0);
    let at = Vec3::new(0.0, 0.0, -10.0);
    let lods = cull.map(|distance| {
        let id = create_entity(&mut scene, "Crate_LOD", Some(Primitive::Box));
        scene.world.transform_mut(id).unwrap().position = at;
        scene.world.set_static(id, true);
        scene.world.mesh_mut(id).unwrap().max_draw_distance = distance;
        id
    });
    let root = scene.world.spawn("Crate".to_string());
    scene.world.transform_mut(root).unwrap().position = at;
    scene.world.set_static(root, true);
    let levels = [0.5, 0.01]
        .into_iter()
        .zip(lods)
        .map(|(screen_height, r)| LodLevel {
            screen_height,
            renderers: vec![r],
            ..Default::default()
        })
        .collect();
    let lod = LodGroupComponent {
        levels,
        size: 1.0,
        ..Default::default()
    };
    scene.world.set_lod_group(root, Some(lod));
    scene
}

fn two_frames(scene: &Scene) -> Option<[RenderCounters; 2]> {
    let mut r: Renderer = crate::test_gpu::headless_or_skip(48, 32)?;
    let mut view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, 48, 32);
    let out = view.color_target_view().unwrap();
    let mut cam = Camera::new(Vec3::ZERO, -90.0, 0.0);
    cam.fov = 60.0;
    Some([0, 1].map(|_| {
        r.render(&mut view, scene, &cam, &out, false);
        r.frame_counters
    }))
}

#[test]
fn gpu_a_cull_on_any_level_takes_the_whole_group_out_of_the_bake() {
    let Some([lod0, _]) = two_frames(&group([0.0, 0.0])) else {
        return;
    };
    for cull in [[1000.0, 0.0], [0.0, 1000.0]] {
        let Some([bake, cached]) = two_frames(&group(cull)) else {
            return;
        };
        assert_eq!(
            bake.shadow_cull_tested, lod0.shadow_cull_tested,
            "{cull:?}: the level shown and LOD0 were both drawn"
        );
        assert_eq!(cached.shadow_cull_tested, 0, "{cull:?}: {cached:?}");
        assert_eq!(bake.shadow_size_culled, 0, "{bake:?}");
    }
    let Some([bake, cached]) = two_frames(&group([0.0, 5.0])) else {
        return;
    };
    assert_eq!(cached.shadow_cull_tested, 0, "{cached:?}");
    assert_eq!(
        bake.shadow_size_culled,
        bake.shadow_cull_tested - bake.shadow_frustum_culled
    );
    assert!(bake.shadow_size_culled > 0, "{bake:?}");
}
