use glam::Vec3;

use super::assert_common;
use crate::bake::report::probes::{report, scene_fingerprint, Timeline, FAR};
use crate::bake::report::{Kind, Stages};
use crate::bake::steps::Stage;
use rusty_edit::authoring::{create_entity, Primitive};
use rusty_scene::Scene;

fn measured(scene: &Scene) -> serde_json::Value {
    let level = rusty_lighting::placement::FitScene::of(scene);
    report(scene, &mut Stages::start(), 0, &level).to_json()
}

#[test]
fn a_dynamic_object_far_from_every_probe_is_listed() {
    let mut scene = Scene::new();
    scene.probes.add_probe(Vec3::ZERO);
    scene.probes.add_probe(Vec3::new(2.0, 0.0, 0.0));
    for (x, name, is_static) in [
        (1.0, "Near", false),
        (30.0, "Far", false),
        (60.0, "Wall", true),
    ] {
        let id = create_entity(&mut scene, name, Some(Primitive::Box));
        scene.world.transform_mut(id).expect("new").position = Vec3::new(x, 0.0, 0.0);
        scene.world.set_static(id, is_static);
    }
    let report = measured(&scene);
    assert_common(&report, Kind::Probes);
    let workers = crate::bake::report::threads();
    assert_eq!(report["threads"], workers, "traced on the CPU");
    assert_eq!(report["settings"]["samples"], 64 * 8, "rays a probe");
    assert_eq!(report["count"], 2);
    assert_eq!(report["bounds"]["max"], serde_json::json!([2.0, 0.0, 0.0]));
    let far = &report["farObjects"];
    assert_eq!(
        far["count"], 1,
        "the static wall is lightmapped, not probe-lit: {far}"
    );
    assert_eq!(far["list"][0]["name"], "Far");
    let nearest = far["list"][0]["nearest"].as_f64().unwrap();
    assert!(
        nearest > FAR as f64 && (nearest - 28.0).abs() < 0.01,
        "{nearest}"
    );
}

#[test]
fn a_probe_set_with_no_probes_reports_nothing_near() {
    let mut scene = Scene::new();
    create_entity(&mut scene, "Crate", Some(Primitive::Box));
    let report = measured(&scene);
    assert!(report["bounds"]["min"].is_null());
    assert!(
        report["farObjects"]["list"][0]["nearest"].is_null(),
        "no probe at all"
    );
}

#[test]
fn the_timeline_gives_each_stage_its_own_time() {
    let mut t = Timeline::default();
    let light = |done| Stage::Light { done, total: 4 };
    let reflection = |done| Stage::Reflection { done, total: 2 };
    let start = std::time::Instant::now();
    let ms = std::time::Duration::from_millis;
    let stages = [
        light(0),
        light(1),
        light(3),
        reflection(0),
        reflection(1),
        Stage::Done,
    ];
    for (at, stage) in [0, 2, 5, 9, 14, 20].into_iter().zip(stages) {
        t.note_at(stage, start + ms(at));
    }
    assert_eq!(t.light, ms(9), "every step of the trace");
    assert_eq!(t.reflections, [ms(5), ms(6)]);
    let (light, reflection) = t.stages();
    let light = light.to_json();
    assert_eq!(light[0]["name"], "trace");
    assert_eq!(light.as_array().map(Vec::len), Some(1));
    assert_eq!(reflection.total(), t.reflections.iter().sum());
}

#[test]
fn the_fingerprint_moves_with_a_colour_the_bake_reads() {
    use rusty_components::{MaterialAsset, MaterialComponent};
    let mut scene = Scene::new();
    let wall = create_entity(&mut scene, "Wall", Some(Primitive::Box));
    scene.world.set_static(wall, true);
    scene
        .materials
        .insert("paint".into(), MaterialAsset::default());
    let paint = Some(MaterialComponent {
        materials: vec!["paint".into()],
    });
    scene.world.set_material(wall, paint);
    let before = scene_fingerprint(&scene);
    assert_eq!(
        scene_fingerprint(&scene),
        before,
        "the same scene, the same print"
    );
    let paint = scene.materials.get_mut("paint").expect("in the library");
    paint.base_color = [1.0, 0.0, 0.0];
    let red = scene_fingerprint(&scene);
    assert_ne!(red, before, "an albedo change rebakes");
    scene
        .materials
        .get_mut("paint")
        .expect("in the library")
        .emissive = [2.0; 3];
    let glowing = scene_fingerprint(&scene);
    assert_ne!(glowing, red, "so does an emission change");
    scene.ambient_intensity += 0.5;
    assert_ne!(scene_fingerprint(&scene), glowing, "and the ambient");
    let ambient = scene_fingerprint(&scene);
    scene.skybox.rotation = 90.0;
    assert_ne!(scene_fingerprint(&scene), ambient, "and the sky's look");
    scene.lighting_settings.reflections.resolution = 16;
    assert_ne!(
        scene_fingerprint(&scene),
        glowing,
        "and the lighting settings"
    );
}
