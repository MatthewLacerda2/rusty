//! A light-probe bake of a whole scene: what each light mode and sky leaves in a probe.

use glam::Vec3;

use super::bake_scene_probes;
use crate::bake::progress::BakeLog;
use rusty_components::{LightComponent, LightMode, MaterialAsset};
use rusty_scene::create::{primitive_mesh_component, Primitive};
use rusty_scene::lighting::sh::Sh9;
use rusty_scene::{AmbientMode, MaterialComponent, Scene};
use rusty_test_support::panorama::fixture as panorama_fixture;

pub(super) fn floor_scene(mode: Option<LightMode>) -> Scene {
    let mut scene = Scene::new();
    scene.ambient_intensity = 0.0;
    scene.materials.insert(
        "white".into(),
        MaterialAsset {
            base_color: [1.0; 3],
            ..MaterialAsset::default()
        },
    );
    let floor = scene.add_entity("Floor".into());
    scene
        .world
        .set_mesh(floor, primitive_mesh_component(Primitive::Box));
    scene.world.set_static(floor, true);
    scene
        .world
        .set_material(floor, Some(MaterialComponent::new("white")));
    {
        let mut t = scene.world.transform_mut(floor).unwrap();
        t.position = Vec3::new(0.0, -0.5, 0.0);
        t.scale = Vec3::new(20.0, 1.0, 20.0);
    }
    if let Some(mode) = mode {
        let lamp = scene.add_entity("Lamp".into());
        scene.world.transform_mut(lamp).unwrap().position = Vec3::new(0.0, 3.0, 0.0);
        let light = LightComponent {
            intensity: 4.0,
            range: 20.0,
            inner_cone: 0.0,
            outer_cone: 0.0,
            mode,
            ..rusty_scene::create::default_light()
        };
        scene.world.set_light(lamp, Some(light));
    }
    scene.probes.add_probe(Vec3::new(0.0, 1.0, 0.0));
    scene
}

fn bake(mut scene: Scene) -> Sh9 {
    bake_scene_probes(&mut scene, &mut BakeLog::off()).unwrap();
    scene.probes.probes()[0].sh
}

#[test]
fn each_light_mode_bakes_its_own_share() {
    let unlit = bake(floor_scene(None));
    let [realtime, mixed, baked] = LightMode::ALL.map(|m| bake(floor_scene(Some(m))));
    let down = |sh: &Sh9| sh.eval(Vec3::NEG_Y).x;
    let up = |sh: &Sh9| sh.eval(Vec3::Y).x;
    assert_eq!(realtime, unlit, "a Realtime light bakes nothing");
    assert!(
        down(&mixed) > down(&unlit) + 0.05,
        "a Mixed light's bounce off the floor: {}",
        down(&mixed)
    );
    assert!(
        (down(&baked) - down(&mixed)).abs() < down(&mixed) * 0.25,
        "a Baked light bounces like a Mixed one: {} vs {}",
        down(&baked),
        down(&mixed)
    );
    assert!(
        up(&baked) - up(&mixed) > 0.6,
        "a Baked light's direct light is in the probe: {} vs {}",
        up(&baked),
        up(&mixed)
    );
}

#[test]
fn an_empty_panorama_scene_bakes_the_skys_light() {
    let mut scene = Scene::new();
    scene.ambient.mode = AmbientMode::Skybox;
    scene.ambient_intensity = 1.5;
    // Mild in linear light: a starker sky rings below 0, and the bake then reads brighter.
    scene.skybox_path = panorama_fixture("2963.png", [133, 168, 239], [207, 176, 133], 30);
    let want = scene.drawn_ambient().radiance();
    scene.probes.add_probe(Vec3::ZERO);
    let baked = bake(scene);
    for n in [Vec3::Y, Vec3::NEG_Y, Vec3::X, Vec3::new(0.0, 0.6, 0.8)] {
        let got = baked.eval(n) / std::f32::consts::PI;
        let want = want.at(n);
        assert!(got.abs_diff_eq(want, 5e-3), "{n}: {got} vs {want}");
    }
    assert!(baked.eval(Vec3::Y).z > baked.eval(Vec3::Y).x, "blue above");
}

#[test]
fn the_scenes_seed_and_multiplier_reach_the_trace() {
    let with = |edit: fn(&mut rusty_scene::lighting::settings::BakeSettings)| {
        let mut scene = floor_scene(Some(LightMode::Mixed));
        edit(&mut scene.lighting_settings.lightmaps);
        bake(scene)
    };
    let as_set = with(|_| {});
    assert_eq!(as_set, with(|_| {}), "a re-bake writes the same bytes");
    assert_ne!(as_set, with(|s| s.light_probe_sample_multiplier = 1));
    assert_ne!(as_set, with(|s| s.seed = 9));
}

#[test]
fn the_scenes_bounces_reach_the_trace() {
    let down = |bounces| {
        let mut scene = floor_scene(Some(LightMode::Mixed));
        let floor = scene.world.find_by_name("Floor").unwrap();
        let ceiling = scene.add_entity("Ceiling".into());
        let mesh = scene.world.mesh(floor).map(|m| m.clone());
        scene.world.set_mesh(ceiling, mesh);
        scene.world.set_static(ceiling, true);
        {
            let mut t = scene.world.transform_mut(ceiling).unwrap();
            (t.position, t.scale) = (Vec3::new(0.0, 5.0, 0.0), Vec3::new(20.0, 1.0, 20.0));
        }
        scene.lighting_settings.lightmaps.bounces = bounces;
        bake(scene).eval(Vec3::NEG_Y).x
    };
    let (one, five) = (down(1), down(5));
    assert!(five > one * 1.1, "one {one}, five {five}");
}

#[test]
fn a_dropped_trace_stops_its_worker() {
    let mut scene = floor_scene(Some(LightMode::Mixed));
    scene.lighting_settings.lightmaps.samples = 4096;
    for i in 0..5000 {
        scene
            .probes
            .add_probe(Vec3::new(i as f32 * 0.001, 1.0, 0.0));
    }
    let trace = super::ProbeTrace::start(&scene, &scene.probes, None).unwrap();
    let progress = std::sync::Arc::downgrade(&trace.progress);
    drop(trace);
    assert!(progress.upgrade().is_none(), "the worker is gone");
}
