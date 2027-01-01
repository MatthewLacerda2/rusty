//! What a glass ball shows where its ray meets nothing: under the air in front of it, and where a
//! camera drew no sky of its own.

use glam::Vec3;

use super::{at, ball, camera, glass, shot, shot_from, EYE, RES};
use rusty_components::{CameraComponent, RefractionModel};
use rusty_scene::{ClearFlags, FogMode, Scene};

const VIEWMODEL: u8 = 5;
/// Behind the camera: no ray meets it.
const NO_WALL: f32 = 60.0;

fn clear() -> Scene {
    ball(glass(RefractionModel::Sphere), NO_WALL)
}

#[test]
fn gpu_a_ball_in_thick_fog_shows_the_fog_and_not_a_bright_sky() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = clear();
    let places = [(0.0, 0.0), (0.0, -0.6), (0.85, 0.0), (0.0, -0.9)];
    let px = shot(&mut r, &scene);
    for (across, up) in places {
        let [red, green, _] = at(&px, across, up);
        assert!(green > red + 100, "the sky in clear air: {red} {green}");
    }
    scene.fog.mode = FogMode::Exponential;
    (scene.fog.density, scene.fog.start) = (2.0, 0.0);
    scene.fog.color = Vec3::new(1.0, 0.0, 0.0);
    let px = shot(&mut r, &scene);
    for (across, up) in places {
        let [red, green, _] = at(&px, across, up);
        assert!(red > green + 100, "the fog at {across} {up}: {red} {green}");
    }
}

#[test]
fn gpu_a_ball_shows_the_background_colour_its_camera_cleared_to() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut eye = camera();
    eye.clear_flags = ClearFlags::SolidColor;
    eye.background_color = [0.0, 0.0, 1.0];
    let [red, green, blue] = at(&shot_from(&mut r, &clear(), &eye), 0.0, 0.3);
    assert!(
        blue > 100 && green < 20,
        "the background: {red} {green} {blue}"
    );
}

#[test]
fn gpu_a_viewmodels_ball_shows_what_the_camera_under_it_drew() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = ball(glass(RefractionModel::Sphere), -6.0);
    let held = scene.find_entity_by_name("Ball").unwrap();
    scene.world.set_layer(held, VIEWMODEL);
    let pose = Vec3::new(0.0, 0.0, EYE);
    for (name, lens) in [
        (
            "World",
            CameraComponent {
                culling_mask: !(1 << VIEWMODEL),
                ..Default::default()
            },
        ),
        (
            "Viewmodel",
            CameraComponent {
                render_order: 1,
                clear_flags: ClearFlags::DepthOnly,
                culling_mask: 1 << VIEWMODEL,
                ..Default::default()
            },
        ),
    ] {
        let id = scene.add_entity(name.to_owned());
        scene.world.transform_mut(id).unwrap().position = pose;
        scene.world.set_camera(id, Some(lens));
    }
    let px = shot(&mut r, &scene);
    // Green is the sky, four hundredths of it in the sheen.
    let [high, low] = [0.3, -0.3].map(|up| at(&px, 0.0, up));
    assert!(high[2] > 100 && high[1] < 80, "blue on top: {high:?}");
    assert!(low[0] > 100 && low[1] < 80, "red below: {low:?}");
}
