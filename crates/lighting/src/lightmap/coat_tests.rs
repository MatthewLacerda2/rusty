//! Which of a scene's slots are drawn by their surface shaders, and the runs they paint.

use glam::Vec3;

use super::pane_tests::{lamp, lit, near};
use super::run_tests::{library, panel};
use super::*;
use rusty_components::MaterialAsset;
use rusty_scene::Scene;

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
    let mut lamp = shaded(&["neon"]);
    let id = lamp.world.ids_with_mesh()[0];
    (lamp.world).set_light(id, Some(rusty_scene::create::default_light()));
    assert!(drawn(&lamp, &[]).0.is_empty(), "a light's own mesh");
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

/// A malformed file's: its rays would count other triangles than its sheet.
#[test]
fn a_run_that_ends_inside_a_triangle_is_not_painted() {
    let mut scene = shaded(&["neon", "neon"]);
    let id = scene.world.ids_with_mesh()[0];
    let mut mesh = scene.world.mesh(id).unwrap().clone();
    mesh.ranges = vec![0..7, 7..12];
    scene.world.set_mesh(id, Some(mesh));
    let (asked, baked) = drawn(&scene, &[]);
    assert!(asked.is_empty());
    let sun = lamp(LightShape::Directional { direction: Vec3::Y });
    let lights = vec![sun];
    assert!(lit(&BakeScene { lights, ..baked }).0.indirect.is_finite());
}
