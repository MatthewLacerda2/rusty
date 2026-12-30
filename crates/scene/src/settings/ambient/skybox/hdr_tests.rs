//! A float panorama's light: its full range up to the cap, turned and scaled by the scene.

use std::f32::consts::PI;

use glam::{Quat, Vec3};

use super::{capped, decodes, project, AMBIENT_TEXEL_CAP};
use crate::lighting::probe_fill::fibonacci_sphere;
use crate::{AmbientMode, AmbientRadiance, Scene, Sh9};
use rusty_test_support::panorama::{self, SPOT_SIZE};

fn spot(name: &str, value: f32) -> String {
    panorama::spot(name, value, 1)
}

fn spot_dir() -> Vec3 {
    panorama::spot_dir(1).into()
}

/// The solid angle of the spot's texel, on the row under the horizon.
fn spot_angle() -> f32 {
    let (w, h) = SPOT_SIZE;
    2.0 * PI / w as f32 * (PI / h as f32).sin()
}

fn lit_by(path: String) -> Scene {
    let mut scene = Scene::new();
    scene.ambient.mode = AmbientMode::Skybox;
    scene.ambient_intensity = 1.0;
    scene.skybox_path = path;
    scene
}

fn strongest(sky: &AmbientRadiance) -> Vec3 {
    let dirs = fibonacci_sphere(20_000).into_iter();
    dirs.max_by(|a, b| sky.at(*a).y.total_cmp(&sky.at(*b).y))
        .unwrap()
}

#[test]
fn a_texel_at_1000_lights_at_its_value() {
    let mut want = Sh9::zero();
    want.add_sample(spot_dir(), Vec3::splat(1000.0), spot_angle());
    let want = AmbientRadiance::Sky(want);
    for name in ["lit.hdr", "lit.exr"] {
        let sky = lit_by(spot(name, 1000.0)).drawn_ambient().radiance();
        for n in [spot_dir(), Vec3::Y, -spot_dir()] {
            let (got, want) = (sky.at(n).y, want.at(n).y);
            assert!(
                (got - want).abs() <= 0.01 * want + 1e-4,
                "{name} {n}: {got} vs {want}"
            );
        }
    }
}

#[test]
fn exposure_tint_and_rotation_change_the_light_with_no_new_projection() {
    let mut scene = lit_by(spot("turned.hdr", 1000.0));
    let still = scene.drawn_ambient().radiance();
    let before = decodes();
    scene.skybox.exposure = 0.5;
    scene.skybox.tint = Vec3::new(1.0, 0.5, 0.0);
    for degrees in [0.0f32, 40.0, 90.0, 250.0] {
        scene.skybox.rotation = degrees;
        let sky = scene.drawn_ambient().radiance();
        let turn = Quat::from_rotation_y(degrees.to_radians());
        let want = turn * spot_dir();
        let got = strongest(&sky);
        assert!(got.dot(want) > 0.999, "{degrees}: {got} for {want}");
        let gained = still.at(spot_dir()) * Vec3::new(0.5, 0.25, 0.0);
        let at = sky.at(want);
        assert!(at.abs_diff_eq(gained, 1e-3), "{degrees}: {at} for {gained}");
    }
    assert_eq!(decodes(), before);
}

#[test]
fn a_sun_disc_does_not_ring_the_ambient() {
    let sun = Vec3::new(0.5, 0.6, -0.3).normalize();
    let edge = (0.53f32.to_radians() * 0.5).cos();
    let (w, h) = (2048, 1024);
    let texels = |top: fn(Vec3) -> Vec3| {
        (0..h).flat_map(move |y| {
            (0..w).map(move |x| {
                let theta = (y as f32 + 0.5) / h as f32 * PI;
                let phi = (x as f32 + 0.5) / w as f32 * 2.0 * PI - PI;
                let (st, ct) = theta.sin_cos();
                let dir = Vec3::new(st * phi.cos(), ct, st * phi.sin());
                top(Vec3::splat(if dir.dot(sun) > edge { 65504.0 } else { 0.5 }))
            })
        })
    };
    let spread = |sh: Sh9| {
        let sky = AmbientRadiance::Sky(sh);
        let lit = fibonacci_sphere(2000).into_iter().map(|n| sky.at(n).y);
        let (lo, hi) = lit.fold((f32::MAX, 0.0f32), |(lo, hi), v| (lo.min(v), hi.max(v)));
        eprintln!("[sun] {lo}..{hi}");
        (lo, hi)
    };
    let (lo, hi) = spread(project((w, h), texels(capped)));
    assert!(lo > 0.495 && hi < 0.53, "{lo}..{hi}");
    let (lo, hi) = spread(project((w, h), texels(|t| t)));
    assert!(lo < 0.47 && hi > 1.5, "the disc rings uncapped: {lo}..{hi}");
}

#[test]
fn the_cap_holds_luminance_and_keeps_the_hue() {
    let at_most = Vec3::splat(AMBIENT_TEXEL_CAP * 0.999);
    assert_eq!(capped(at_most), at_most);
    let orange = Vec3::new(4000.0, 2000.0, 0.0);
    let held = capped(orange);
    let luminance = rusty_core::color::luminance(held);
    assert!((luminance - AMBIENT_TEXEL_CAP).abs() < 0.01, "{held}");
    assert!((held.x / held.y - 2.0).abs() < 1e-5, "{held}");
}

/// The renderer uploads such a file clamped at 1.
#[test]
fn a_float_file_typed_as_data_lights_as_it_is_drawn() {
    use rusty_asset::sidecar::{self, ImportSettings, TextureType};
    let path = spot("data.hdr", 1000.0);
    let mut settings = ImportSettings::default();
    settings.texture.texture_type = TextureType::SingleChannel;
    sidecar::save(std::path::Path::new(&path), &settings).unwrap();
    let got = lit_by(path).drawn_ambient().radiance().at(spot_dir()).y;
    let want = lit_by(spot("one.hdr", 1.0)).drawn_ambient().radiance();
    assert!((got - want.at(spot_dir()).y).abs() < 1e-6, "{got}");
}
