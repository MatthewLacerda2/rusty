//! A ray hit's specular: a metal reflects the environment along its own reflected ray (the
//! probe its object reads, else the sky), not black; a dielectric adds only its small reflection.

mod blend_key;
mod rough;
mod unlit;

use glam::Vec3;

use super::super::fixture::{Surface, MIRROR};
use super::{mean, room, shot, ABOVE};
use crate::ibl::ktx2_encode::encode_cubemap;
use crate::ibl::reflection_prefilter::source::encode_face;
use crate::ibl::reflection_prefilter::PrefilteredCubemap;
use crate::Renderer;
use rusty_components::MaterialAsset;
use rusty_scene::Scene;

pub(super) const METAL: Surface = ([1.0; 3], 1.0, 0.0);

pub(super) fn cube(surface: Surface, tune: impl FnOnce(&mut MaterialAsset)) -> Scene {
    let mut s = room(MIRROR, true, |_| {});
    let c = s.materials.get_mut("cube").unwrap();
    (c.base_color, c.metallic, c.roughness) = surface;
    c.emissive = [0.0; 3];
    tune(c);
    s
}

pub(super) fn reading(r: &mut Renderer, what: &str, scene: &Scene) -> [i32; 3] {
    let m = mean(&shot(r, scene));
    eprintln!("[ssr] mixed specular, {what}: {m:?}");
    m
}

/// A probe whose mip `i`, `4 >> i` texels a side, is `mips[i]` all over.
pub(super) fn probe_cube(name: &str, mips: &[Vec3]) -> String {
    let mip = |(i, &c): (usize, &Vec3)| {
        let face = encode_face(&vec![c; (4usize >> i).pow(2)]);
        std::array::from_fn(|_| face.clone())
    };
    let cube = PrefilteredCubemap {
        mips: mips.iter().enumerate().map(mip).collect(),
        base_size: 4,
    };
    let path = rusty_test_support::temp::dir().join(name);
    rusty_core::fs::written::write(&path, &encode_cubemap(&cube)).unwrap();
    path.to_string_lossy().into_owned()
}

pub(super) fn green_probe() -> String {
    probe_cube("ssr_rays_green_probe.ktx2", &[Vec3::new(0.02, 0.6, 0.02)])
}

/// A probe around the cube alone: the floor, outside it, reads the sky.
pub(super) fn probed(scene: &mut Scene, cubemap: &str) {
    let set = &mut scene.reflection_probes;
    let i = set.add(ABOVE, Vec3::new(6.0, 3.0, 6.0));
    set.set_cubemap(i, cubemap.to_string());
}

#[test]
fn gpu_mixed_reflects_the_sky_in_a_metal_hit_not_black() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    for roughness in [0.0, 1.0] {
        let metal = cube(METAL, |c| c.roughness = roughness);
        let c = reading(&mut r, &format!("a metal at roughness {roughness}"), &metal);
        // Read [81, 87, 96] at roughness 1 on lavapipe; black before a hit had a specular.
        assert!(c.iter().all(|&v| v > 40), "the sky, not black: {c:?}");
    }
    let gold = cube(([1.0, 0.6, 0.1], 1.0, 0.0), |_| {});
    let [red, green, blue] = reading(&mut r, "a gold metal", &gold);
    assert!(
        red > green && green > blue,
        "tinted by its F0: {red} {green} {blue}"
    );
}

#[test]
fn gpu_mixed_a_metal_hit_reads_its_own_probe_and_follows_its_removal() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let mut scene = cube(METAL, |_| {});
    let sky = reading(&mut r, "no probe", &scene);
    probed(&mut scene, &green_probe());
    let [red, green, blue] = reading(&mut r, "in a green probe", &scene);
    assert!(
        green > red + 40 && green > blue + 40,
        "the probe's green, not the sky {sky:?}: {red} {green} {blue}"
    );
    let builds = r.ray_probe_builds();
    reading(&mut r, "a frame later", &scene);
    assert_eq!(
        r.ray_probe_builds(),
        builds,
        "a still frame keeps the blends"
    );
    scene.clear_reflection_probes();
    let again = reading(&mut r, "the probe removed", &scene);
    let near = (0..3).all(|c| (again[c] - sky[c]).abs() <= 4);
    assert!(near, "the sky again: {again:?} against {sky:?}");
}

#[test]
fn gpu_mixed_a_dielectric_hit_changes_only_by_its_small_reflection() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    let white = ([1.0; 3], 0.0, 0.5);
    let lit = reading(&mut r, "a dielectric", &cube(white, |_| {}));
    let bare = reading(
        &mut r,
        "one reflecting nothing",
        &cube(white, |c| c.specular = 0.0),
    );
    assert!(bare.iter().all(|&v| v > 20), "lit by its diffuse: {bare:?}");
    let change = (0..3).map(|c| (lit[c] - bare[c]).abs()).max().unwrap();
    assert!(
        change <= 12,
        "its 4% reflection moves it a little: {lit:?} {bare:?}"
    );
}

#[test]
fn gpu_mixed_a_dark_glossy_metal_beam_is_not_reflected_black() {
    let Some(mut r) = super::super::fixture::renderer() else {
        return;
    };
    // A game's gate beam, under a bright probe: almost all its look is specular.
    let mut beam = cube(([0.03, 0.025, 0.06], 0.85, 0.2), |_| {});
    probed(&mut beam, &green_probe());
    let c = reading(&mut r, "the gate's metal beam", &beam);
    assert!(c[1] > 20, "its reflection of the probe shows: {c:?}");
}
