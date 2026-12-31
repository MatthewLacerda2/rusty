use glam::Vec3;

use super::{panorama, procedural};
use crate::lighting::probe_fill::fibonacci_sphere;
use crate::{AmbientMode, AmbientRadiance, Scene, SkySettings};
use rusty_core::color::srgb_to_linear;
use rusty_test_support::panorama::fixture as panorama_fixture;

const NORMALS: [Vec3; 5] = [
    Vec3::Y,
    Vec3::NEG_Y,
    Vec3::X,
    Vec3::NEG_X,
    Vec3::new(0.0, 0.6, 0.8),
];

fn skybox_scene(path: &str) -> Scene {
    let mut scene = Scene::new();
    scene.ambient.mode = AmbientMode::Skybox;
    scene.skybox_path = path.to_string();
    scene
}

#[test]
fn a_constant_panorama_lights_every_normal_alike() {
    let image = image::RgbaImage::from_pixel(128, 64, image::Rgba([51, 102, 204, 255]));
    let sky = AmbientRadiance::Sky(panorama::project(
        (128, 64),
        panorama::bytes(image.as_raw(), true),
    ));
    let want = Vec3::from([51, 102, 204].map(srgb_to_linear));
    for n in NORMALS {
        assert!(sky.at(n).abs_diff_eq(want, 2e-3), "{n}: {}", sky.at(n));
        assert!(
            sky.incoming(n).abs_diff_eq(want, 2e-3),
            "{n}: {}",
            sky.incoming(n)
        );
    }
}

#[test]
fn the_skys_incoming_cosine_averages_to_its_unbaked_ambient() {
    let dirs = fibonacci_sphere(20_000);
    let path = panorama_fixture("avg.png", [60, 100, 220], [160, 110, 60], 40);
    let skies = [
        Scene::new().sky,
        SkySettings {
            cloud_coverage: 1.0,
            ..SkySettings::default()
        },
    ];
    let mut cases: Vec<_> = skies
        .iter()
        .map(|s| AmbientRadiance::Sky(procedural::radiance(s, Vec3::new(0.3, 0.5, 0.9))))
        .collect();
    cases.push(skybox_scene(&path).drawn_ambient().radiance());
    for sky in cases {
        for n in NORMALS {
            let sum: Vec3 = dirs
                .iter()
                .map(|d| sky.incoming(*d) * n.dot(*d).max(0.0))
                .sum();
            let average = sum * (4.0 / dirs.len() as f32);
            assert!(
                average.abs_diff_eq(sky.at(n), 2e-3),
                "{n}: {average} vs {}",
                sky.at(n)
            );
            assert!(sky.at(n).abs_diff_eq(sky.at_l2(n).max(Vec3::ZERO), 1e-5));
        }
    }
}

#[test]
fn the_panorama_lights_by_direction_and_follows_its_file() {
    let path = panorama_fixture("dir.png", [60, 100, 220], [160, 110, 60], 40);
    let mut scene = skybox_scene(&path);
    scene.ambient_intensity = 2.0;
    let sky = scene.drawn_ambient().radiance();
    let (up, down) = (sky.at(Vec3::Y), sky.at(Vec3::NEG_Y));
    assert!(
        up.z > down.z && down.x > up.x,
        "blue above, orange below: {up} {down}"
    );
    assert!(sky.at(Vec3::X).x > sky.at(Vec3::NEG_X).x, "the warmer east");
    scene.ambient_intensity = 1.0;
    assert!(scene
        .drawn_ambient()
        .radiance()
        .at(Vec3::Y)
        .abs_diff_eq(up * 0.5, 1e-6));
    let other = panorama_fixture("other.png", [160, 110, 60], [60, 100, 220], 0);
    scene.skybox_path = other;
    let flipped = scene.drawn_ambient().radiance().at(Vec3::Y);
    assert!(flipped.x > flipped.z, "orange above now: {flipped}");
    panorama_fixture("dir.png", [10, 10, 10], [10, 10, 10], 0);
    rusty_core::fs::written::note_written(&path);
    scene.skybox_path = path;
    let dim = scene.drawn_ambient().radiance().at(Vec3::Y);
    assert!(
        dim.abs_diff_eq(Vec3::splat(srgb_to_linear(10)), 2e-3),
        "{dim}"
    );
}

#[test]
fn the_procedural_sky_lights_without_a_panorama_and_is_affine_in_its_colour() {
    let scene = skybox_scene("");
    let drawn = scene.drawn_ambient();
    assert_eq!(drawn.gradient, None);
    let sky = drawn.radiance();
    assert!(sky.at(Vec3::Y).max_element() > sky.at(Vec3::NEG_Y).max_element());
    let color = Vec3::new(0.9, 0.2, 0.4);
    let s = SkySettings::default();
    let (memo, fresh) = (
        procedural::radiance(&s, color),
        procedural::project(&s, color),
    );
    for n in NORMALS {
        assert!(memo.eval(n).abs_diff_eq(fresh.eval(n), 1e-4), "{n}");
    }
    let missing = skybox_scene("no/such/sky.png").drawn_ambient();
    assert_eq!(missing.skybox, drawn.skybox);
}

#[test]
fn an_8_bit_panorama_lights_as_the_sky_pass_samples_it() {
    use rusty_asset::sidecar::{self, ImportSettings};
    let path = panorama_fixture("grey.png", [128; 3], [128; 3], 0);
    let lit = || {
        let mut scene = skybox_scene(&path);
        scene.ambient_intensity = 1.0;
        scene.drawn_ambient().radiance().at(Vec3::Y)
    };
    let decoded = lit();
    assert!(decoded.abs_diff_eq(Vec3::splat(0.216), 2e-3), "{decoded}");
    let mut settings = ImportSettings::default();
    settings.texture.srgb = false;
    sidecar::save(std::path::Path::new(&path), &settings).unwrap();
    let linear = lit();
    assert!(linear.abs_diff_eq(Vec3::splat(0.502), 2e-3), "{linear}");
}
