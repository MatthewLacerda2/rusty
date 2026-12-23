//! A static mesh on its light's own entity bounces and emits as any other and shades every light
//! but that one; drawn unlit, it takes no lightmap.

use glam::Vec3;

use super::tests::settings;
use super::*;
use rusty_components::{LightComponent, LightMode, LightType, MaterialAsset, MaterialComponent};
use rusty_scene::create::{default_light, primitive_mesh_component, Primitive};
use rusty_scene::Scene;

/// A 1 m box round a lamp at the origin, and as wide a one at `x = 5` with none.
fn bulbs(emissive: f32) -> (Scene, u32) {
    let mut scene = Scene::new();
    scene.ambient_intensity = 0.0;
    let glow = MaterialAsset {
        emissive: [emissive; 3],
        ..MaterialAsset::default()
    };
    scene.materials.insert("glow".to_string(), glow);
    let mut bulb = |x: f32| {
        let id = scene.add_entity("Bulb".to_string());
        let mesh = primitive_mesh_component(Primitive::Box);
        scene.world.set_mesh(id, mesh);
        scene.world.set_static(id, true);
        let materials = vec!["glow".to_string()];
        let slots = MaterialComponent { materials };
        scene.world.set_material(id, Some(slots));
        let mut t = scene.world.transform_mut(id).expect("a transform");
        t.position.x = x;
        drop(t);
        id
    };
    let (own, _) = (bulb(0.0), bulb(5.0));
    let light = LightComponent {
        light_type: LightType::Point,
        intensity: 8.0,
        range: 30.0,
        mode: LightMode::Baked,
        ..default_light()
    };
    scene.world.set_light(own, Some(light));
    (scene, own)
}

#[test]
fn a_lamps_own_mesh_lets_its_light_out_and_another_stops_it() {
    let (scene, _) = bulbs(0.0);
    let baked = BakeScene::gather(&scene, &|_, _| None);
    let lamps: Vec<_> = baked.meshes.iter().map(|m| m.lamp).collect();
    assert_eq!(lamps, [Some(0), None]);
    let probes = [Vec3::X * 3.0, Vec3::X * 8.0];
    let sh = baked_direct_sh(&baked, &probes);
    let toward = |i: usize| sh[i].eval(Vec3::NEG_X).x;
    assert!(toward(0) > 0.1, "past its own bulb: {}", toward(0));
    assert_eq!(toward(1), 0.0, "behind the other box");
    let mut masked = baked.clone();
    masked.lights[0].mask_channel = Some(2);
    let mask = mixed_occlusion(&masked, &probes);
    assert_eq!((mask[0].z, mask[1].z), (1.0, 0.0));
}

#[test]
fn another_light_is_shaded_by_a_lamps_mesh() {
    let (scene, _) = bulbs(0.0);
    let mut baked = BakeScene::gather(&scene, &|_, _| None);
    let shape = LightShape::Point {
        position: Vec3::X * -3.0,
        range: 30.0,
    };
    let other = BakeLight {
        shape,
        ..baked.lights[0]
    };
    baked.lights = vec![other, baked.lights[0]];
    baked.meshes[0].lamp = Some(1);
    baked.lights[1].bakes_direct = false;
    let sh = baked_direct_sh(&baked, &[Vec3::X * 3.0]);
    assert_eq!(sh[0].eval(Vec3::NEG_X).x, 0.0);
}

/// The lamp is direct light and the mesh emission: together they are each alone, summed.
#[test]
fn a_glowing_bulb_adds_its_emission_to_its_lamps_light_once() {
    let lit = |emissive: f32, lamp: bool| {
        let (scene, _) = bulbs(emissive);
        let mut baked = BakeScene::gather(&scene, &|_, _| None);
        baked.meshes.truncate(1);
        baked.meshes[0].runs[0].albedo = Vec3::ZERO;
        if !lamp {
            baked.lights.clear();
        }
        let s = BakeSettings {
            samples: 4096,
            light_probe_sample_multiplier: 1,
            ..settings()
        };
        let progress = BakeProgress::default();
        let lit = bake_probes(&baked, &s, &[Vec3::X * 3.0], &progress);
        lit.expect("never cancelled")[0].sh.eval(Vec3::NEG_X).x
    };
    let (glow, lamp, both) = (lit(3.0, false), lit(0.0, true), lit(3.0, true));
    assert!(glow > 0.1 && lamp > 0.1, "{glow} {lamp}");
    assert!((both - glow - lamp).abs() < 0.01 * both, "{both}");
}

#[test]
fn it_takes_no_lightmap() {
    let (scene, own) = bulbs(1.0);
    let maps = bake(&BakeScene::gather(&scene, &|_, _| None), &settings());
    assert_eq!(maps.len(), 1);
    assert!(maps[0].entity != own);
    let density = BakeScene::density(&scene, own, &settings());
    assert_eq!(density, Density::default());
}
