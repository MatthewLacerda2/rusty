//! An emitter that stops no ray is counted once, by aimed and crossing rays together, and hides
//! nothing; a two-sided surface bounces and emits from its back, still inside geometry.

use glam::Vec3;

use super::super::bake::triangles;
use super::super::input::{BakeMesh, BakeScene};
use super::super::probe::bake_probes;
use super::super::rays::Rays;
use super::super::rng::Rng;
use super::super::tests::{quad, settings};
use super::super::BakeProgress;
use super::Tracer;
use rusty_scene::lighting::settings::BakeSettings;

/// A `side` square of `glow`, 2 m over the origin, facing down.
fn pane(side: f32, glow: f32) -> BakeMesh {
    let p = |x: f32, z: f32| Vec3::new(x * side, 2.0, z * side);
    let mut m = quad(
        7,
        [p(-0.5, -0.5), p(0.5, -0.5), p(0.5, 0.5), p(-0.5, 0.5)],
        Vec3::ZERO,
    );
    m.runs[0].emissive = Vec3::splat(glow);
    m
}

fn glass(mut m: BakeMesh) -> BakeMesh {
    m.runs[0].occludes = false;
    m
}

fn two_sided(mut m: BakeMesh) -> BakeMesh {
    m.runs[0].two_sided = true;
    m
}

/// Seen from its back.
fn turned(mut m: BakeMesh) -> BakeMesh {
    m.indices.chunks_exact_mut(3).for_each(|t| t.swap(1, 2));
    m.normals.iter_mut().for_each(|n| *n = -*n);
    m
}

fn dark(meshes: Vec<BakeMesh>) -> BakeScene {
    BakeScene {
        meshes,
        ..Default::default()
    }
}

/// A probe at the origin, facing up.
fn probe(scene: &BakeScene, rays: u32) -> f32 {
    let s = BakeSettings {
        samples: rays,
        light_probe_sample_multiplier: 1,
        ..settings()
    };
    let lit = bake_probes(scene, &s, &[Vec3::ZERO], &BakeProgress::default());
    lit.expect("never cancelled")[0].sh.eval(Vec3::Y).x
}

/// A texel at the origin, facing up.
fn texel(scene: &BakeScene, paths: u32) -> f32 {
    let rays = Rays::build(triangles(scene));
    let mut rng = Rng::new(3, 0, 0);
    let tracer = Tracer::new(scene, &rays);
    (tracer.texel(Vec3::ZERO, Vec3::Y, (paths, 1), 3, &mut rng))
        .indirect
        .x
}

fn near(got: f32, want: f32, share: f32, what: &str) {
    assert!(
        (got - want).abs() <= share * want,
        "{what}: {got} vs {want}"
    );
}

#[test]
fn a_small_pane_is_counted_once_over_many_rays() {
    // `L · A / d²`, read back through L2, which overshoots a point of light by about 6%.
    let want = 400.0 * 0.01 / 4.0 * 1.0625;
    let small = |m: fn(BakeMesh) -> BakeMesh| dark(vec![m(pane(0.1, 400.0))]);
    near(probe(&small(glass), 32_768), want, 0.03, "a glass pane");
    let behind = small(|m| turned(two_sided(glass(m))));
    near(probe(&behind, 32_768), want, 0.03, "its back");
}

/// So wide that crossing rays and aimed ones each carry a share.
#[test]
fn a_wide_pane_lights_as_much_as_a_solid_one() {
    for side in [1.0, 6.0] {
        let solid = dark(vec![pane(side, 2.0)]);
        let open = dark(vec![glass(pane(side, 2.0))]);
        let back = dark(vec![turned(two_sided(glass(pane(side, 2.0))))]);
        let solid_back = dark(vec![turned(two_sided(pane(side, 2.0)))]);
        for (scene, what) in [
            (&open, "glass"),
            (&back, "back"),
            (&solid_back, "solid back"),
        ] {
            near(probe(scene, 32_768), probe(&solid, 32_768), 0.02, what);
            near(texel(scene, 32_768), texel(&solid, 32_768), 0.02, what);
        }
    }
}

#[test]
fn a_one_sided_pane_lights_nothing_behind_it() {
    for m in [glass(pane(2.0, 2.0)), pane(2.0, 2.0)] {
        let scene = dark(vec![turned(m)]);
        assert_eq!((probe(&scene, 512), texel(&scene, 512)), (0.0, 0.0));
    }
}

#[test]
fn panes_add_up_to_each_other_and_to_the_sky_behind_them() {
    let raised = |m: BakeMesh, y: f32| BakeMesh {
        positions: m.positions.iter().map(|p| *p + Vec3::Y * y).collect(),
        ..m
    };
    let one = |y| dark(vec![raised(glass(pane(3.0, 1.0)), y)]);
    let mut all = dark(
        [one(0.0), one(0.7)]
            .into_iter()
            .flat_map(|s| s.meshes)
            .collect(),
    );
    all.sky = Vec3::splat(0.5).into();
    let sky = BakeScene {
        meshes: Vec::new(),
        ..all.clone()
    };
    let sum = |lit: &dyn Fn(&BakeScene) -> f32| lit(&one(0.0)) + lit(&one(0.7)) + lit(&sky);
    near(probe(&all, 8192), sum(&|s| probe(s, 8192)), 0.02, "probe");
    near(
        texel(&all, 20_000),
        sum(&|s| texel(s, 20_000)),
        0.02,
        "texel",
    );
}

#[test]
fn a_two_sided_sheet_bounces_from_its_back_and_still_reads_as_inside() {
    let mut sheet = turned(pane(8.0, 0.0));
    sheet.runs[0].albedo = Vec3::splat(0.8);
    let lit = |m: BakeMesh| {
        let mut floor = turned(pane(8.0, 0.0));
        floor.runs[0].albedo = Vec3::splat(0.5);
        floor.positions.iter_mut().for_each(|p| p.y = -0.5);
        let mut scene = dark(vec![m, floor]);
        scene.sky = Vec3::ONE.into();
        let rays = Rays::build(triangles(&scene));
        let mut rng = Rng::new(1, 0, 0);
        let valid = Tracer::new(&scene, &rays).valid(Vec3::ZERO, Vec3::Y, 0.9, &mut rng);
        // Toward the sheet alone: the floor is behind the texel.
        (texel(&scene, 8192), valid)
    };
    let (one, both) = (lit(sheet.clone()), lit(two_sided(sheet)));
    assert!(both.0 > one.0 + 0.05, "{} over {}", both.0, one.0);
    assert_eq!((one.1, both.1), (false, false), "valid under each");
}
