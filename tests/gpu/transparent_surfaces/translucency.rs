//! Thin translucency (HDRP's thin *Translucent* type): an opaque leaf-green
//! card with the sun behind it is dark on the side the camera sees, until its
//! transmission lets the sunlight through.

use glam::{Quat, Vec3};
use rusty::components::MaterialAsset;
use rusty::scene::lighting::DiffuseModel;
use rusty::scene::Camera;

use super::{mean_in, shot, slab, stage_with, SIZE};

/// The card facing the camera under a black sky, the sun shining through it toward
/// the camera, its material letting `transmission` through.
fn card(transmission: f32) -> rusty::scene::Scene {
    let behind = Quat::from_rotation_y(std::f32::consts::PI) * Quat::from_rotation_x(-0.3);
    let mut scene = stage_with(behind, |_| {});
    crate::gpu::black_sky(&mut scene);
    scene.ambient_intensity = 0.0;
    let leaf = MaterialAsset {
        base_color: [0.4, 0.8, 0.2],
        roughness: 1.0,
        transmission,
        ..MaterialAsset::default()
    };
    slab(
        &mut scene,
        "Card",
        Vec3::ZERO,
        Vec3::new(4.0, 4.0, 0.01),
        leaf,
    );
    scene
}

#[test]
fn a_backlit_translucent_card_glows_through() {
    let cam = Camera::new(Vec3::new(0.0, 0.0, 3.0), -90.0, 0.0);
    let Some(dark) = shot(&card(0.0), &cam, "translucency_off") else {
        return;
    };
    let lit = shot(&card(1.0), &cam, "translucency_on").unwrap();
    let middle = (SIZE / 4, 3 * SIZE / 4);
    let (dark, lit) = (
        mean_in(&dark, middle, middle),
        mean_in(&lit, middle, middle),
    );
    eprintln!("[1523] backlit card: opaque {dark:.1}, translucent {lit:.1}");
    assert!(
        lit > dark * 1.5 + 10.0,
        "the sun comes through: {lit:.1} vs {dark:.1}"
    );
}

/// The sun's shadow is read on the side it lights alone, so each side's still has to be found.
#[test]
fn a_blocker_before_the_sun_darkens_a_glowing_card() {
    let cam = Camera::new(Vec3::new(0.0, 0.0, 3.0), -90.0, 0.0);
    let Some(open) = shot(&card(1.0), &cam, "translucency_open") else {
        return;
    };
    let mut scene = card(1.0);
    let (at, size) = (Vec3::new(0.0, 0.0, -1.0), Vec3::new(8.0, 8.0, 0.1));
    slab(&mut scene, "Blocker", at, size, MaterialAsset::default());
    let blocked = shot(&scene, &cam, "translucency_blocked").unwrap();
    let middle = (SIZE / 4, 3 * SIZE / 4);
    let [open, blocked] = [open, blocked].map(|px| mean_in(&px, middle, middle));
    eprintln!("[3083] glowing card: open {open:.1}, blocked {blocked:.1}");
    assert!(blocked < 0.2 * open, "{blocked:.1} of {open:.1}");
}

/// Half-Lambert lights a side turned from the sun, so that side reads its shadow too.
#[test]
fn a_wrapped_side_turned_from_the_sun_keeps_its_shadow() {
    let cam = Camera::new(Vec3::new(0.0, 0.0, 3.0), -90.0, 0.0);
    let grazing = Quat::from_rotation_y(std::f32::consts::PI) * Quat::from_rotation_x(-1.2);
    let card = |receives: bool| {
        let mut scene = stage_with(grazing, |_| {});
        crate::gpu::black_sky(&mut scene);
        scene.ambient_intensity = 0.0;
        scene.lighting_settings.diffuse_model = DiffuseModel::HalfLambert;
        let white = MaterialAsset {
            roughness: 1.0,
            receive_shadows: receives,
            ..MaterialAsset::default()
        };
        let size = Vec3::new(4.0, 4.0, 0.2);
        slab(&mut scene, "Card", Vec3::ZERO, size, white);
        scene
    };
    let Some(lit) = shot(&card(false), &cam, "wrapped_lit") else {
        return;
    };
    let shadowed = shot(&card(true), &cam, "wrapped_shadowed").unwrap();
    let middle = (SIZE / 4, 3 * SIZE / 4);
    let [lit, shadowed] = [lit, shadowed].map(|px| mean_in(&px, middle, middle));
    eprintln!("[3083] wrapped card: no shadow {lit:.1}, its own {shadowed:.1}");
    assert!(lit > 10.0, "control: the wrap lights it, {lit:.1}");
    assert!(shadowed < 0.3 * lit, "{shadowed:.1} of {lit:.1}");
}
