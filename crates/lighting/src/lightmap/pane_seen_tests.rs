//! What a bounce or a probe's ray finds past a pane, or on one that glows.

use glam::{Vec2, Vec3};

use super::pane_tests::{ceiling, lit, near, pane, scene, THROUGH};
use super::rays::Rays;
use super::rng::Rng;
use super::trace::Tracer;
use super::*;

fn glowing(half: f32, y: f32) -> BakeMesh {
    let mut m = ceiling(half, y, Vec3::ZERO);
    m.runs[0].emissive = Vec3::splat(3.0);
    m
}

#[test]
fn a_pane_tints_the_sky_and_an_emitter_however_a_ray_finds_them() {
    // Small: found by aimed rays. Wide: by chance too.
    for (above, sky) in [
        (vec![], 1.0),
        (vec![glowing(0.2, 3.0)], 0.0),
        (vec![glowing(3.0, 3.0)], 0.0),
    ] {
        let clear = lit(&scene(above.clone(), Vec::new(), sky));
        let mut meshes = above.clone();
        meshes.push(pane(2.0, 0.4, false));
        let tinted = lit(&scene(meshes, Vec::new(), sky));
        let what = format!("{} emitters, sky {sky}", above.len());
        near(tinted.0.indirect, clear.0.indirect * THROUGH, &what);
        near(tinted.1, clear.1 * THROUGH, &what);
    }
}

#[test]
fn a_glowing_pane_is_tinted_by_those_before_it_and_not_by_itself() {
    let glass = |y| {
        let mut m = glowing(3.0, y);
        m.runs[0].occludes = false;
        m
    };
    let mut own = glass(3.0);
    own.runs[0].skin = pane(0.0, 0.4, false).runs[0].skin.clone();
    let clear = lit(&scene(vec![glass(3.0)], Vec::new(), 0.0));
    let itself = lit(&scene(vec![own], Vec::new(), 0.0));
    near(itself.0.indirect, clear.0.indirect, "its own light");
    let past = lit(&scene(
        vec![glass(3.0), pane(2.0, 0.4, false)],
        Vec::new(),
        0.0,
    ));
    near(past.0.indirect, clear.0.indirect * THROUGH, "texel");
    near(past.1, clear.1 * THROUGH, "probe");
}

#[test]
fn a_pane_neither_buries_a_texel_nor_loses_its_lightmap() {
    let glass = pane(0.5, 0.4, false);
    let scene = scene(vec![glass], Vec::new(), 1.0);
    let rays = Rays::of(&scene);
    let tracer = Tracer::new(&scene, &rays);
    let mut rng = Rng::new(1, 0, 0);
    assert!(tracer.valid(Vec3::ZERO, Vec3::NEG_Y, 1.0, &mut rng));
    assert!(tracer.valid(Vec3::Y, Vec3::NEG_Y, 1.0, &mut rng));
    assert_eq!(scene.meshes[0].lightmap_uvs[1], Vec2::X);
    assert!(scene.meshes[0].receives_lightmap());
}
