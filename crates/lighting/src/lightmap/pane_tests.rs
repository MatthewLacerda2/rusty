//! A pane between a surface and a lamp tints its light.

use glam::Vec3;

use super::rays::Rays;
use super::rng::Rng;
use super::tests::{quad, settings};
use super::trace::Tracer;
use super::*;
use rusty_components::ShadowCasting;

const RED: Vec3 = Vec3::new(1.0, 0.25, 0.0);
/// `0.6 * lerp(1, RED, 0.4)`.
pub(super) const THROUGH: Vec3 = Vec3::new(0.6, 0.42, 0.36);

/// A square `half` wide either way at height `y`, facing down.
pub(super) fn ceiling(half: f32, y: f32, albedo: Vec3) -> BakeMesh {
    let p = |x: f32, z: f32| Vec3::new(x * half, y, z * half);
    quad(
        9,
        [p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0)],
        albedo,
    )
}

pub(super) fn pane(y: f32, opacity: f32, multiplies: bool) -> BakeMesh {
    let mut m = ceiling(50.0, y, RED);
    m.runs[0].occludes = false;
    m.runs[0].skin = Skin::Pane {
        opacity,
        multiplies,
    };
    m
}

fn lamp(shape: LightShape) -> BakeLight {
    BakeLight {
        shape,
        radiance: Vec3::splat(5.0),
        bakes_direct: true,
        mask_channel: Some(0),
    }
}

fn point() -> LightShape {
    LightShape::Point {
        position: Vec3::Y * 4.0,
        range: 20.0,
    }
}

pub(super) fn scene(meshes: Vec<BakeMesh>, lights: Vec<BakeLight>, sky: f32) -> BakeScene {
    BakeScene {
        meshes,
        lights,
        sky: Vec3::splat(sky).into(),
        ..Default::default()
    }
}

/// A texel at the origin facing up, and a probe there read upward.
pub(super) fn lit(scene: &BakeScene) -> (TexelLight, Vec3) {
    let rays = Rays::of(scene);
    let tracer = Tracer::new(scene, &rays);
    let mut rng = Rng::new(3, 0, 0);
    let texel = tracer.texel(Vec3::ZERO, Vec3::Y, (8192, 1024), 2, &mut rng);
    let s = BakeSettings {
        samples: 8192,
        light_probe_sample_multiplier: 1,
        ..settings()
    };
    let probe = bake_probes(scene, &s, &[Vec3::ZERO], &BakeProgress::default());
    (texel, probe.expect("never cancelled")[0].sh.eval(Vec3::Y))
}

pub(super) fn near(got: Vec3, want: Vec3, what: &str) {
    let off = (got - want).abs().max_element();
    assert!(off <= 0.02 * want.max_element(), "{what}: {got} vs {want}");
}

#[test]
fn a_pane_tints_a_lamps_light_and_dims_its_shadowmask() {
    let (clear, clear_probe) = lit(&scene(Vec::new(), vec![lamp(point())], 0.0));
    let cases = [
        (vec![pane(2.0, 0.4, false)], THROUGH),
        (
            vec![pane(2.0, 0.4, false), pane(3.0, 0.4, false)],
            THROUGH * THROUGH,
        ),
        (vec![pane(2.0, 0.4, true)], THROUGH / 0.6),
        (vec![pane(2.0, 1.0, false)], Vec3::ZERO),
        (vec![pane(5.0, 0.4, false)], Vec3::ONE),
    ];
    for (panes, through) in cases {
        let (texel, probe) = lit(&scene(panes, vec![lamp(point())], 0.0));
        near(texel.direct, clear.direct * through, "texel");
        near(probe, clear_probe * through, "probe");
        let off = texel.mask.x - rusty_core::color::luminance(through);
        assert!(off.abs() < 1e-5, "{}", texel.mask);
    }
}

/// The panel is first probed at a few points, and may pass for neither all lit nor all hidden.
#[test]
fn a_pane_over_part_of_an_area_light_tints_that_part() {
    let area = LightShape::Area(AreaShape {
        center: Vec3::Y * 4.0,
        right: Vec3::X * 2.0,
        up: Vec3::Z * 2.0,
        forward: Vec3::NEG_Y,
        range: 20.0,
    });
    let clear = lit(&scene(Vec::new(), vec![lamp(area)], 0.0)).0;
    let mut half = pane(2.0, 0.4, false);
    half.positions.iter_mut().for_each(|p| p.x = p.x.max(0.0));
    let (whole, half) = (
        lit(&scene(vec![pane(2.0, 0.4, false)], vec![lamp(area)], 0.0)).0,
        lit(&scene(vec![half], vec![lamp(area)], 0.0)).0,
    );
    near(whole.direct, clear.direct * THROUGH, "whole");
    near(half.direct, clear.direct * (THROUGH + 1.0) * 0.5, "half");
}

#[test]
fn shadow_casting_decides_which_rays_a_pane_tints() {
    let clear = lit(&scene(Vec::new(), vec![lamp(point())], 1.0)).0;
    for (mode, shadow, bounce) in [
        (ShadowCasting::Off, Vec3::ONE, THROUGH),
        (ShadowCasting::ShadowsOnly, THROUGH, Vec3::ONE),
    ] {
        let mut m = pane(2.0, 0.4, false);
        m.cast_shadows = mode;
        let got = lit(&scene(vec![m], vec![lamp(point())], 1.0)).0;
        near(got.direct, clear.direct * shadow, "lamp");
        near(got.indirect, clear.indirect * bounce, "sky");
    }
}

#[test]
fn a_lamps_own_glass_and_a_pane_faded_by_its_vertices_tint_nothing() {
    let clear = lit(&scene(Vec::new(), vec![lamp(point())], 0.0)).0;
    let mut own = pane(2.0, 0.4, false);
    own.lamp = Some(0);
    let mut faded = pane(2.0, 0.4, false);
    faded.colors = vec![[255, 255, 255, 0]; 4];
    for m in [own, faded] {
        let got = lit(&scene(vec![m], vec![lamp(point())], 0.0)).0;
        assert_eq!((got.direct, got.mask), (clear.direct, clear.mask));
    }
}
