//! What one probe's rays must hold beyond an even room: a small bright lamp, a broken scene, the
//! same bytes on any thread count, a cancel.

use glam::Vec3;

use super::super::tests::{floor, quad, settings, wall};
use super::super::{BakeLight, BakeMesh, LightShape};
use super::*;

fn lit_corner() -> BakeScene {
    let sun = BakeLight {
        shape: LightShape::Directional {
            direction: Vec3::new(1.0, -1.0, 0.0).normalize(),
        },
        radiance: Vec3::splat(3.0),
        bakes_direct: true,
        mask_channel: None,
    };
    BakeScene {
        meshes: vec![floor(), wall()],
        lights: vec![sun],
        sky: Vec3::splat(0.3).into(),
        ..Default::default()
    }
}

/// A `size` square of `radiance`, 2 m over the origin, facing down.
fn bulb(size: f32, radiance: f32) -> BakeMesh {
    let p = |x: f32, z: f32| Vec3::new(x * size, 2.0, z * size);
    let corners = [p(-0.5, -0.5), p(0.5, -0.5), p(0.5, 0.5), p(-0.5, 0.5)];
    let mut mesh = quad(7, corners, Vec3::ZERO);
    mesh.runs[0].emissive = Vec3::splat(radiance);
    mesh
}

#[test]
fn a_small_bright_lamp_is_neither_missed_nor_clamped() {
    let scene = BakeScene {
        meshes: vec![bulb(0.1, 400.0)],
        ..Default::default()
    };
    let few = BakeSettings {
        samples: 64,
        light_probe_sample_multiplier: 1,
        ..settings()
    };
    let lit = bake_probes(&scene, &few, &[Vec3::ZERO], &BakeProgress::default()).unwrap();
    // `L · A / d²`, read back through L2, which overshoots a point of light by about 6%.
    let want = 400.0 * 0.01 / 4.0 * 1.0625;
    let got = lit[0].sh.eval(Vec3::Y).x;
    assert!((got - want).abs() < 0.05 * want, "{got} vs {want}");
}

#[test]
fn the_same_bytes_on_any_thread_count_and_another_seed_moves_them() {
    let scene = lit_corner();
    let at: Vec<Vec3> = (0..20)
        .map(|i| Vec3::new(0.1 * i as f32 - 1.0, 0.5, 0.0))
        .collect();
    let on = |settings: &BakeSettings, threads| {
        let progress = BakeProgress::default();
        let lit = bake_probes_on(&scene, settings, &at, &progress, threads).unwrap();
        assert_eq!((progress.done(), progress.total()), (20, 20));
        lit
    };
    let alone = on(&settings(), 1);
    assert_eq!(alone, on(&settings(), 4));
    assert!(alone.iter().all(|l| l.sh != Sh9::zero()));
    let reseeded = BakeSettings {
        seed: 8,
        ..settings()
    };
    assert_ne!(alone, on(&reseeded, 4));
}

#[test]
fn a_cancel_ends_the_bake_and_no_probes_is_no_bake() {
    let (scene, cancelled) = (lit_corner(), BakeProgress::default());
    cancelled.cancel();
    assert_eq!(
        bake_probes(&scene, &settings(), &[Vec3::Y; 8], &cancelled),
        None
    );
    assert_eq!(cancelled.done(), 0, "no probe was traced");
    let none = bake_probes(&scene, &settings(), &[], &BakeProgress::default());
    assert_eq!(none, Some(Vec::new()));
}

#[test]
fn a_broken_material_lamp_or_position_leaves_every_probe_finite() {
    let mut scene = lit_corner();
    scene.meshes[1].runs[0].emissive = Vec3::splat(f32::INFINITY);
    scene.meshes[0].runs[0].albedo = Vec3::NAN;
    scene.lights[0].radiance = Vec3::splat(f32::INFINITY);
    scene.lights[0].bakes_direct = false;
    let at = [Vec3::Y, Vec3::NAN, Vec3::INFINITY, Vec3::splat(1e30)];
    let lit = bake_probes(&scene, &settings(), &at, &BakeProgress::default()).unwrap();
    let finite = |l: &ProbeLight| l.sh.coeffs.iter().flatten().all(|c| c.is_finite());
    assert!(lit.iter().all(finite), "{lit:?}");
}
