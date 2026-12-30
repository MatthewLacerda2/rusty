use rusty_scene::SkyboxSettings;
use rusty_snyder::sky::{Body, BodyLight, MoonLight};

use super::*;

fn sky(light: Body) -> Sky {
    let body = |toward: Vec3, rotation, intensity| BodyLight {
        toward,
        rotation,
        color: Vec3::new(1.0, 0.8, 0.5),
        intensity,
    };
    let half = 0.5_f32.sqrt();
    Sky {
        path: "assets/sky.hdr".into(),
        light,
        sun: body(
            Vec3::new(0.0, half, -half),
            Vec3::new(-45.0, 180.0, 0.0),
            1.3,
        ),
        moon: MoonLight {
            light: body(Vec3::new(half, half, 0.0), Vec3::new(-45.0, 90.0, 0.0), 0.2),
            phase: 1.0,
        },
        gain: 1.0,
        horizon: Vec3::ONE,
    }
}

fn light(scene: &mut Scene, light_type: LightType, intensity: f32) -> u32 {
    let id = scene.add_entity("Light".to_string());
    let mut light = crate::authoring::default_light();
    (light.light_type, light.intensity) = (light_type, intensity);
    scene.world.set_light(id, Some(light));
    id
}

fn shines(scene: &Scene, id: u32) -> Vec3 {
    scene.world.transform_direction(id, Vec3::NEG_Z)
}

#[test]
fn a_sky_sets_the_skybox_the_ambient_and_the_brightest_directional_light() {
    let mut scene = Scene::new();
    let lamp = light(&mut scene, LightType::Point, 90.0);
    let fill = light(&mut scene, LightType::Directional, 0.2);
    let off = light(&mut scene, LightType::Directional, 5.0);
    scene.world.set_active(off, false);
    let sun = light(&mut scene, LightType::Directional, 1.0);
    scene
        .world
        .set_world_rotation(sun, from_euler_degrees(Vec3::new(10.0, 20.0, 30.0)));
    scene.skybox = SkyboxSettings {
        exposure: 2.0,
        rotation: 90.0,
        tint: Vec3::X,
    };
    scene.ambient.mode = AmbientMode::Color;

    let given = sky(Body::Sun);
    assert_eq!(apply_sky(&mut scene, &given, None), Ok(Some(sun)));
    assert_eq!(scene.skybox_path, given.path);
    let look = scene.skybox;
    assert_eq!(
        (look.exposure, look.rotation, look.tint),
        (2.0, 0.0, Vec3::X)
    );
    assert_eq!(scene.ambient.mode, AmbientMode::Skybox);
    assert!(shines(&scene, sun).abs_diff_eq(-given.sun.toward, 1e-5));
    let set = scene.world.light(sun).unwrap().clone();
    assert_eq!((set.color, set.intensity), (given.sun.color, 1.3));
    for (id, was) in [(lamp, 90.0), (fill, 0.2), (off, 5.0)] {
        assert_eq!(scene.world.light(id).unwrap().intensity, was);
    }
}

#[test]
fn the_light_named_is_the_one_set_under_its_parent_too() {
    let mut scene = Scene::new();
    light(&mut scene, LightType::Directional, 3.0);
    let pivot = scene.add_entity("Pivot".to_string());
    scene
        .world
        .set_world_rotation(pivot, from_euler_degrees(Vec3::new(0.0, 70.0, 15.0)));
    let named = light(&mut scene, LightType::Directional, 0.1);
    scene.set_parent(named, Some(pivot)).unwrap();
    let given = sky(Body::Moon);
    assert_eq!(apply_sky(&mut scene, &given, Some(named)), Ok(Some(named)));
    assert!(shines(&scene, named).abs_diff_eq(-given.moon.light.toward, 1e-5));
    assert_eq!(scene.world.light(named).unwrap().intensity, 0.2);
}

#[test]
fn a_light_that_cannot_be_a_sun_is_refused_and_none_at_all_still_sets_the_sky() {
    let mut scene = Scene::new();
    let lamp = light(&mut scene, LightType::Point, 1.0);
    let empty = scene.add_entity("Empty".to_string());
    for id in [lamp, empty, 9999] {
        assert!(apply_sky(&mut scene, &sky(Body::Sun), Some(id)).is_err());
    }
    let mut broken = sky(Body::Sun);
    broken.sun.rotation.y = f32::INFINITY;
    assert!(apply_sky(&mut scene, &broken, None).is_err());
    assert!(scene.skybox_path.is_empty(), "a refusal changes nothing");
    assert_eq!(apply_sky(&mut scene, &sky(Body::Sun), None), Ok(None));
    assert_eq!(scene.skybox_path, "assets/sky.hdr");
}
