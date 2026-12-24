//! A gather split from its maps' averages, and the levels of a LOD Group a bake's rays see.

use std::cell::Cell;

use glam::Vec3;

use super::run_tests::panel;
use super::tests::settings;
use super::*;
use rusty_components::{LodGroupComponent, LodLevel, MaterialAsset, ReceiveGi};
use rusty_scene::test_levels::block;
use rusty_scene::Scene;

fn entities(scene: &Scene) -> Vec<u32> {
    let read = UnreadScene::for_probes(scene)
        .read(MapReads::averages(&|_, _| None), &BakeProgress::default());
    read.unwrap().meshes.iter().map(|m| m.entity).collect()
}

/// A 1 m box inside a 3 m one, both centred 2 m up, as levels 0 and 1 of a group.
fn prop() -> (Scene, u32, [u32; 2]) {
    let mut scene = Scene::new();
    let centre = Vec3::new(0.0, 2.0, 0.0);
    let boxed = |scene: &mut Scene, half: f32| {
        let (lo, hi) = (centre - Vec3::splat(half), centre + Vec3::splat(half));
        block(scene, "Level", lo, hi)
    };
    let levels = [boxed(&mut scene, 0.5), boxed(&mut scene, 1.5)];
    let group = scene.add_entity("Prop".to_string());
    let of = |r: u32| LodLevel {
        renderers: vec![r],
        ..LodLevel::default()
    };
    let component = LodGroupComponent {
        levels: levels.map(of).to_vec(),
        size: 1.0,
        ..Default::default()
    };
    scene.world.set_lod_group(group, Some(component));
    (scene, group, levels)
}

#[test]
fn each_map_is_averaged_once_and_a_cancel_stops_at_the_next() {
    let mut scene = Scene::new();
    for (key, map) in [("a", "a.png"), ("b", "b.png"), ("again", "a.png")] {
        let material = MaterialAsset {
            base_color_map: Some(map.into()),
            ..MaterialAsset::default()
        };
        scene.materials.insert(key.to_string(), material);
    }
    panel(&mut scene, Some(&["a", "b"]));
    panel(&mut scene, Some(&["again"]));
    let reads = Cell::new(0);
    let progress = BakeProgress::default();
    let cancel = Cell::new(false);
    let average = |_: &rusty_asset::MapRef, _| {
        reads.set(reads.get() + 1);
        if cancel.get() {
            progress.cancel();
        }
        Some(Vec3::splat(0.25))
    };
    let read = UnreadScene::for_probes(&scene).read(MapReads::averages(&average), &progress);
    let runs = read.unwrap().meshes.into_iter().flat_map(|m| m.runs);
    assert!(runs.map(|r| r.albedo).all(|a| a == Vec3::splat(0.25)));
    assert_eq!(reads.replace(0), 2, "one read a map");
    cancel.set(true);
    let read = UnreadScene::for_probes(&scene).read(MapReads::averages(&average), &progress);
    assert!(read.is_none());
    assert_eq!(reads.get(), 1, "nothing is read past the cancel");
}

#[test]
fn a_probe_beside_a_prop_is_not_inside_its_coarser_level() {
    let (mut scene, _, [fine, _]) = prop();
    scene.ambient_color = Vec3::ONE;
    scene.ambient_intensity = 1.0;
    let input = UnreadScene::for_probes(&scene)
        .read(MapReads::averages(&|_, _| None), &BakeProgress::default());
    let at = [Vec3::new(1.0, 2.0, 0.0)];
    let progress = BakeProgress::default();
    let lit = bake_probes(&input.unwrap(), &settings(), &at, &progress).unwrap();
    let away = lit[0].sh.eval(Vec3::X).x / std::f32::consts::PI;
    let sky = scene.drawn_ambient().radiance().at(Vec3::X).x;
    assert!((away - sky).abs() < 0.1 * sky, "{away} against {sky}");
    assert_eq!(entities(&scene), vec![fine]);
}

#[test]
fn the_level_a_probe_sees_is_the_finest_one_baked() {
    let (mut scene, group, [fine, coarse]) = prop();
    scene.world.set_static(fine, false);
    assert_eq!(entities(&scene), vec![coarse], "a dynamic level 0");
    scene.world.set_static(fine, true);
    let mut shared = scene.world.lod_group(group).unwrap().clone();
    shared.levels[0].renderers.push(coarse);
    scene.world.set_lod_group(group, Some(shared));
    assert_eq!(entities(&scene), vec![fine, coarse], "level 0 holds both");
    scene.world.set_lod_group(group, None);
    assert_eq!(entities(&scene), vec![fine, coarse], "no group");
}

#[test]
fn a_group_switched_off_hides_no_level() {
    let (mut scene, group, levels) = prop();
    scene.world.set_active(group, false);
    assert_eq!(entities(&scene), levels);
}

#[test]
fn a_lightmap_bake_passes_over_a_coarser_level_the_probes_light() {
    let (mut scene, group, [fine, coarse]) = prop();
    let read = |scene: &Scene| -> Vec<u32> {
        let read = BakeScene::gather(scene, &|_, _| None);
        read.meshes.iter().map(|m| m.entity).collect()
    };
    assert_eq!(read(&scene), [fine, coarse], "each level has a lightmap");
    for level in [fine, coarse] {
        scene.world.mesh_mut(level).unwrap().receive_gi = ReceiveGi::LightProbes;
    }
    assert_eq!(read(&scene), [fine], "the finest still blocks the light");
    scene.world.set_lod_group(group, None);
    assert_eq!(read(&scene), [fine, coarse], "no group");
}
