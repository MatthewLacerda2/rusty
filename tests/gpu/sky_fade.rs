//! Halfway through a fade a mirror and a white ball lie between what they show under each sky.

use glam::{DVec3, Vec3};
use rusty::components::{MaterialAsset, MaterialComponent};
use rusty::dev::capture::CaptureHost;
use rusty::dev::screenshot::capture_into;
use rusty::edit::authoring::{create_entity, Primitive};
use rusty::scene::{Camera, Scene};
use rusty_test_support::panorama::fixture;

fn ball(sky: &str, metallic: f32) -> Scene {
    let mut scene = Scene::new();
    scene.skybox_path = sky.to_string();
    let id = create_entity(&mut scene, "Ball", Some(Primitive::Sphere));
    scene.world.transform_mut(id).unwrap().scale = Vec3::splat(3.0);
    let worn = MaterialComponent::new("m".to_string());
    scene.world.set_material(id, Some(worn));
    let material = MaterialAsset {
        base_color: [1.0; 3],
        metallic,
        roughness: 1.0 - metallic,
        ..MaterialAsset::default()
    };
    scene.materials.insert("m".to_string(), material);
    scene
}

/// The ball's middle, from above.
fn middle(host: &mut CaptureHost, scene: &Scene) -> Option<DVec3> {
    let cam = Camera::new(Vec3::new(0.0, 5.0, 0.0), -90.0, -89.9);
    let path = crate::temp::dir().join("sky_fade.png");
    if !capture_into(host, scene, &cam, &path, 64, 64).expect("capture") {
        return None;
    }
    let img = image::open(&path).expect("png").to_rgb8();
    let at = (28..36).flat_map(|y| (28..36).map(move |x| (x, y)));
    let sum: DVec3 = at
        .map(|(x, y)| DVec3::from_array(img.get_pixel(x, y).0.map(f64::from)))
        .sum();
    Some(sum / 64.0)
}

#[test]
fn a_mirror_and_a_white_ball_lie_between_the_two_skies_halfway() {
    let red = fixture("fade_mirror_red.png", [190, 40, 40], [190, 40, 40], 0);
    let blue = fixture("fade_mirror_blue.png", [40, 40, 190], [40, 40, 190], 0);
    let mut host = CaptureHost::new();
    for metallic in [1.0, 0.0] {
        let mut scene = ball(&red, metallic);
        let Some(old) = middle(&mut host, &scene) else {
            return;
        };
        scene.begin_sky_fade(&blue, 1.0);
        scene.sky_loaded(true);
        scene.tick_sky_fade(0.5);
        let half = middle(&mut host, &scene).expect("rendered once");
        scene.tick_sky_fade(0.5);
        let new = middle(&mut host, &scene).expect("rendered once");
        eprintln!("[sky fade] metallic {metallic}: {old:.1} {half:.1} {new:.1}");
        assert!(old.x > half.x + 15.0 && half.x > new.x + 15.0);
        assert!(old.z < half.z - 15.0 && half.z < new.z - 15.0);
    }
}
