use std::f32::consts::PI;

use glam::Vec3;

use super::super::tests::{quad, settings};
use super::super::trace::Tracer;
use super::super::{BakeLight, BakeMesh, LightShape};
use super::*;
use rusty_scene::AmbientRadiance;

const AXES: [Vec3; 6] = [
    Vec3::X,
    Vec3::NEG_X,
    Vec3::Y,
    Vec3::NEG_Y,
    Vec3::Z,
    Vec3::NEG_Z,
];

/// A square of half-size `half` centred on `at`, facing `n`.
fn panel(entity: u32, at: Vec3, n: Vec3, half: f32, albedo: Vec3) -> BakeMesh {
    let (t, b) = n.any_orthonormal_pair();
    let (t, b) = (t * half, b * half);
    quad(
        entity,
        [at - t - b, at + t - b, at + t + b, at - t + b],
        albedo,
    )
}

/// A sealed 4 m cube round the origin, its wall toward `AXES[i]` of colour `albedo(i)`.
fn room(albedo: impl Fn(usize) -> Vec3) -> Vec<BakeMesh> {
    let wall = |(i, &n): (usize, &Vec3)| panel(i as u32 + 1, n * 2.0, -n, 2.0, albedo(i));
    AXES.iter().enumerate().map(wall).collect()
}

fn lamp(position: Vec3, radiance: Vec3) -> BakeLight {
    BakeLight {
        shape: LightShape::Point {
            position,
            range: 20.0,
        },
        radiance,
        bakes_direct: false,
        mask_channel: None,
    }
}

fn rays_and_bounces(samples: u32, bounces: u32) -> BakeSettings {
    BakeSettings {
        samples,
        bounces,
        light_probe_sample_multiplier: 1,
        ..settings()
    }
}

fn one(scene: &BakeScene, settings: &BakeSettings, at: Vec3) -> Sh9 {
    let lit = bake_probes(scene, settings, &[at], &BakeProgress::default());
    lit.expect("never cancelled")[0].sh
}

#[test]
fn a_probe_in_a_grey_room_agrees_with_a_texel_facing_the_same_way() {
    let mut meshes = room(|_| Vec3::splat(0.5));
    // A dim glowing sign, so both see the lamp's bounce and an emitter.
    let mut sign = panel(9, Vec3::new(-1.9, 0.3, 0.0), Vec3::X, 0.3, Vec3::ZERO);
    sign.runs[0].emissive = Vec3::splat(3.0);
    meshes.push(sign);
    let scene = BakeScene {
        meshes,
        lights: vec![lamp(Vec3::new(0.5, 1.0, 0.3), Vec3::splat(6.0))],
        ..Default::default()
    };
    let at = Vec3::new(0.2, -0.3, 0.1);
    let sh = one(&scene, &rays_and_bounces(20_000, 5), at);
    let rays = Rays::build(triangles(&scene));
    let tracer = Tracer::new(&scene, &rays);
    for n in AXES {
        let mut rng = Rng::new(3, 0, 0);
        let texel = tracer.texel(at, n, (20_000, 1), 5, &mut rng).indirect.x;
        let probe = sh.eval(n).x / PI;
        assert!(texel > 0.1, "lit: {texel}");
        assert!((probe - texel).abs() < 0.05 * texel, "{n}: {probe} {texel}");
    }
}

#[test]
fn an_open_probe_holds_the_skys_own_light() {
    let gradient = AmbientRadiance::Trilight {
        sky: Vec3::new(0.1, 0.3, 1.2),
        equator: Vec3::splat(0.4),
        ground: Vec3::new(1.2, 0.5, 0.1),
    };
    for sky in [
        AmbientRadiance::Hemisphere(Vec3::new(0.4, 0.8, 1.2)),
        gradient,
    ] {
        let scene = BakeScene {
            sky,
            ..Default::default()
        };
        let sh = one(&scene, &rays_and_bounces(256, 5), Vec3::ZERO);
        for n in AXES {
            let (got, want) = (sh.eval(n) / PI, sky.at_l2(n));
            assert!(got.abs_diff_eq(want, 0.01), "{n}: {got} vs {want}");
        }
    }
}

#[test]
fn a_sealed_room_keeps_the_sky_out() {
    let scene = BakeScene {
        meshes: room(|_| Vec3::ONE),
        sky: Vec3::ONE.into(),
        ..Default::default()
    };
    let sh = one(&scene, &rays_and_bounces(512, 5), Vec3::ZERO);
    assert_eq!(sh, Sh9::zero());
}

#[test]
fn a_red_wall_tints_the_side_facing_it() {
    let red = Vec3::new(0.8, 0.05, 0.05);
    let scene = BakeScene {
        meshes: room(|i| if i == 0 { red } else { Vec3::splat(0.6) }),
        lights: vec![lamp(Vec3::ZERO, Vec3::splat(4.0))],
        ..Default::default()
    };
    let sh = one(&scene, &rays_and_bounces(512, 5), Vec3::ZERO);
    let share = |n: Vec3| sh.eval(n).x / sh.eval(n).y;
    assert!(share(Vec3::X) > 2.0, "facing it: {}", share(Vec3::X));
    assert!(share(Vec3::NEG_X) < 1.5, "behind: {}", share(Vec3::NEG_X));
}
