//! What the flag leaves alone, and when nothing of it runs.

use crate::postfx::effects::ssr;
use glam::Vec3;

use super::super::{at, ball, camera, EYE};
use super::{between_walls, flag, traced, Shown, SIDE};
use rusty_components::{
    CameraComponent, ImageComponent, MaterialAsset, RefractionModel, RenderTarget,
};
use rusty_scene::{Camera, ClearFlags};

const VIEWMODEL: u8 = 5;

#[test]
fn gpu_a_traced_slab_over_a_wall_in_view_looks_as_an_untraced_one() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let look = MaterialAsset {
        transmittance_color: [0.5; 3],
        absorption_distance: 5.0,
        thickness: 0.2,
        ..traced(RefractionModel::Planar)
    };
    let mut scene = ball(look, -6.0);
    let mut shown = Shown::new(&r);
    shown.draw(&mut r, &scene, &camera());
    assert!(shown.texels > 0);
    let traced = [0.4, -0.4].map(|up| at(&shown.px, 0.0, up));
    flag(&mut scene, false);
    shown.draw(&mut r, &scene, &camera());
    let plain = [0.4, -0.4].map(|up| at(&shown.px, 0.0, up));
    for (a, b) in traced.iter().flatten().zip(plain.iter().flatten()) {
        // Measured on lavapipe.
        assert!((a - b).abs() <= 4, "{traced:?} {plain:?}");
    }
}

#[test]
fn gpu_without_a_traced_glass_in_view_nothing_is_traced_or_held() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let mut scene = between_walls(true);
    let mut shown = Shown::new(&r);
    shown.draw(&mut r, &scene, &camera());
    assert!(shown.texels > 0 && ssr::holds_transparent_rays(&shown.view.post_fx));
    assert!(r.holds_ray_shade());

    let away = Camera::new(Vec3::new(0.0, 0.0, EYE), 90.0, 0.0);
    shown.draw(&mut r, &scene, &away);
    assert_eq!(shown.texels, 0, "out of view");
    assert!(!ssr::holds_transparent_rays(&shown.view.post_fx));

    shown.draw(&mut r, &scene, &camera());
    assert!(shown.texels > 0, "back in view");
    flag(&mut scene, false);
    shown.draw(&mut r, &scene, &camera());
    let plain = std::mem::take(&mut shown.px);
    assert!(shown.texels == 0 && !r.holds_ray_shade(), "the flag is off");
    assert!(!ssr::holds_transparent_rays(&shown.view.post_fx));

    flag(&mut scene, true);
    r.quality.ray_traced_refraction.active = false;
    shown.draw(&mut r, &scene, &camera());
    assert!(
        shown.texels == 0 && !r.holds_ray_shade(),
        "the preset's off"
    );
    assert!(shown.px == plain, "the march alone, over the same steps");
}

#[test]
fn gpu_a_render_textures_camera_traces_what_the_main_one_looks_away_from() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let mut scene = between_walls(true);
    let monitor = scene.add_entity("Monitor".to_owned());
    scene.world.transform_mut(monitor).unwrap().position = EYE * Vec3::Z;
    let lens = CameraComponent {
        target_texture: Some(RenderTarget::new("monitor", SIDE, SIDE)),
        ..Default::default()
    };
    scene.world.set_camera(monitor, Some(lens));
    let image = ImageComponent {
        texture: Some("rt:monitor".into()),
        ..Default::default()
    };
    let screen = scene.add_entity("Screen".to_owned());
    scene.world.set_image(screen, Some(image));
    let away = Camera::new(Vec3::new(0.0, 0.0, EYE), 90.0, 0.0);
    let mut shown = Shown::new(&r);
    shown.draw(&mut r, &scene, &away);
    assert!(shown.texels > 0, "the monitor's view of the ball");
}

#[test]
fn gpu_the_flag_does_nothing_on_a_thin_or_unbending_glass() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let mut shown = Shown::new(&r);
    for model in [RefractionModel::None, RefractionModel::Thin] {
        let mut scene = ball(traced(model), -6.0);
        shown.draw(&mut r, &scene, &camera());
        let on = std::mem::take(&mut shown.px);
        assert_eq!(shown.texels, 0, "{model:?}");
        flag(&mut scene, false);
        shown.draw(&mut r, &scene, &camera());
        assert!(on == shown.px, "{model:?}");
    }
}

#[test]
fn gpu_an_overlay_cameras_glass_traces_no_ray() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(SIDE, SIDE) else {
        return;
    };
    let mut scene = between_walls(true);
    let held = scene.find_entity_by_name("Ball").unwrap();
    scene.world.set_layer(held, VIEWMODEL);
    let pose = EYE * Vec3::Z;
    let mut camera_of = |name: &str, lens: CameraComponent| {
        let id = scene.add_entity(name.to_owned());
        scene.world.transform_mut(id).unwrap().position = pose;
        scene.world.set_camera(id, Some(lens));
        id
    };
    let world = camera_of("World", CameraComponent::default());
    let lens = CameraComponent {
        render_order: 1,
        clear_flags: ClearFlags::DepthOnly,
        culling_mask: 1 << VIEWMODEL,
        ..Default::default()
    };
    camera_of("Viewmodel", lens);
    let mut shown = Shown::new(&r);
    for (mask, traces) in [(!(1 << VIEWMODEL), false), (u32::MAX, true)] {
        scene.world.camera_mut(world).unwrap().culling_mask = mask;
        shown.draw(&mut r, &scene, &camera());
        // The glass is drawn twice under the second, and traced from once.
        let all = u64::from((SIDE / 2).pow(2));
        let some = (all / 8..all * 3 / 5).contains(&shown.texels);
        assert!(some == traces && (traces || shown.texels == 0), "{mask:#x}");
    }
}
