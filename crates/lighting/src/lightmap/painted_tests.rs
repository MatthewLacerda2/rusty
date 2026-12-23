//! What a surface shader draws is what a bake's rays bounce, see glow and are tinted by.

use std::sync::Arc;

use glam::Vec3;

use super::pane_tests::{ceiling, lit, near, pane, scene, THROUGH};
use super::run_tests::{library, panel};
use super::*;
use rusty_components::MaterialAsset;
use rusty_scene::Scene;

/// The two triangles of a quad, one sample each.
fn two(first: Drawn, second: Drawn) -> Option<Arc<Paint>> {
    Some(Arc::new(Paint {
        tris: vec![[0, 1], [1, 1]],
        ..Paint::of(&[1, 1], &[first, second])
    }))
}

fn painted(mut mesh: BakeMesh, first: Drawn, second: Drawn) -> BakeMesh {
    mesh.runs[0].paint = two(first, second);
    mesh.settle_paints();
    mesh
}

/// Each triangle a run of its own colours, as the paint has it.
fn split(mesh: &BakeMesh, colours: [Drawn; 2]) -> BakeMesh {
    let mut out = mesh.clone();
    let run = |(k, [albedo, emissive]): (u32, Drawn)| BakeRun {
        end: 3 * k + 3,
        albedo,
        emissive,
        ..mesh.runs[0].clone()
    };
    out.runs = (0..).zip(colours).map(run).collect();
    out
}

#[test]
fn a_painted_surface_glows_and_bounces_as_its_samples_do() {
    let [red, blue] = [Vec3::new(1.0, 0.2, 0.0), Vec3::new(0.0, 0.2, 1.0)];
    let glow = [[Vec3::ZERO, red * 4.0], [Vec3::ZERO, Vec3::ZERO]];
    let bounce = [[red, Vec3::ZERO], [blue, Vec3::ZERO]];
    let sun = super::pane_tests::lamp(LightShape::Directional {
        direction: Vec3::new(0.0, 1.0, 0.0),
    });
    for (colours, lights) in [(glow, vec![]), (bounce, vec![sun])] {
        let mut plain = ceiling(2.0, 1.5, Vec3::ZERO);
        // In the samples already.
        plain.colors = vec![[255; 4]; 4];
        let want = lit(&scene(vec![split(&plain, colours)], lights.clone(), 0.0));
        plain.colors = vec![[9, 9, 9, 255]; 4];
        let mesh = painted(plain, colours[0], colours[1]);
        let got = lit(&scene(vec![mesh], lights, 0.0));
        assert!(want.0.indirect.max_element() > 0.1, "{:?}", want.0);
        near(got.0.indirect, want.0.indirect, "texel");
        near(got.1, want.1, "probe");
    }
}

#[test]
fn a_painted_pane_tints_by_its_samples_and_its_material_s_opacity() {
    let red = Vec3::new(1.0, 0.25, 0.0);
    let mut plain = pane(2.0, 0.4, false);
    plain.runs[0].albedo = Vec3::ZERO;
    let mesh = painted(plain, [red, Vec3::ZERO], [red, Vec3::ZERO]);
    let open = lit(&scene(Vec::new(), Vec::new(), 1.0));
    let got = lit(&scene(vec![mesh], Vec::new(), 1.0));
    near(got.0.indirect, open.0.indirect * THROUGH, "sky");
}

fn shaded(slots: &[&str]) -> Scene {
    let mut s = library();
    let neon = MaterialAsset {
        shader: Some("neon".into()),
        ..MaterialAsset::default()
    };
    let film = MaterialAsset {
        shader: Some("film".into()),
        ..s.materials["glass"].clone()
    };
    s.materials.insert("neon".into(), neon);
    s.materials.insert("film".into(), film);
    panel(&mut s, Some(slots));
    s
}

fn drawn(scene: &Scene, colours: &[Drawn]) -> (Vec<Sheet>, BakeScene) {
    let mut asked = Vec::new();
    let unread = UnreadScene::for_lightmaps(scene).painted(|sheets| {
        asked = sheets.to_vec();
        let all = |(s, c): (&Sheet, &Drawn)| vec![*c; s.sample_count()];
        Some(sheets.iter().zip(colours).map(all).collect())
    });
    let read = unread.read(MapReads::averages(&|_, _| None), &BakeProgress::default());
    (asked, read.expect("never cancelled"))
}

#[test]
fn only_a_shaders_slots_are_drawn_and_no_other_run_is_painted() {
    let colour = [Vec3::new(0.2, 0.4, 1.0), Vec3::new(2.0, 0.0, 4.0)];
    let (asked, baked) = drawn(&shaded(&["black", "neon"]), &[colour]);
    let [sheet] = &asked[..] else {
        panic!("{asked:?}");
    };
    assert_eq!((sheet.slot, sheet.corners.len()), (1, 2));
    assert_eq!(sheet.corners[0][0].position, Vec3::new(0.0, 1.0, -2.0));
    assert_eq!(sheet.sides, [36; 2], "4.47 m at 8 a metre");
    let runs = &baked.meshes[0].runs;
    assert!(runs[0].paint.is_none() && runs[1].paint.is_some());
    near(runs[1].albedo, colour[0], "average albedo");
    near(runs[1].emissive, colour[1], "average emission");

    let plain = UnreadScene::for_lightmaps(&shaded(&["black", "glow"]));
    let asked = std::cell::Cell::new(false);
    drop(plain.painted(|_| {
        asked.set(true);
        None
    }));
    assert!(!asked.get(), "nothing to draw");
    let undrawn = UnreadScene::for_lightmaps(&shaded(&["neon"])).painted(|_| None);
    let read = undrawn.read(MapReads::averages(&|_, _| None), &BakeProgress::default());
    assert!(read.unwrap().meshes[0].runs[0].paint.is_none());
}

/// A half-clear film over a neon run adds half its glow; an opaque layer takes its place.
#[test]
fn a_slot_layered_over_a_run_joins_its_paint() {
    let [a, b] = [[Vec3::X, Vec3::X * 2.0], [Vec3::Y, Vec3::Y * 4.0]];
    let half = [Vec3::Y, Vec3::Y * 2.0];
    for (slots, under, albedo, emission) in [
        (["black", "neon", "film"], a, a[0], a[1] + half[1]),
        (["black", "film", "neon"], a, b[0], a[1] * 0.5 + b[1]),
        (["black", "glow", "film"], a, a[0], a[1] + half[1]),
    ] {
        let (asked, baked) = drawn(&shaded(&slots), &[under, b]);
        assert_eq!(asked.iter().map(|s| s.slot).collect::<Vec<_>>(), [1, 2]);
        let run = &baked.meshes[0].runs[1];
        near(run.albedo, albedo, slots[1]);
        near(run.emissive, emission, slots[1]);
    }
}
