use glam::Vec3;
use serde_json::{json, Value};

use super::scene_path;
use crate::bake::progress::BakeLog;
use crate::bake::report::{probes, read, reflections, Kind, Stages};
use rusty_lighting::placement::{six_levels, FitScene};
use rusty_scene::Scene;

fn both(scene: &Scene) -> [Value; 2] {
    let level = FitScene::of(scene);
    let dir = std::path::Path::new("none");
    let timed = (&mut Stages::start(), &[][..]);
    [
        probes::report(scene, &mut Stages::start(), 0, &level).to_json(),
        reflections::report(scene, timed, dir, 0, &level).to_json(),
    ]
}

#[test]
fn a_level_with_no_probe_reports_all_of_it_unreached() {
    for report in both(&six_levels::shooter()) {
        let fit = &report["fit"];
        assert!(fit["reach"]["points"].as_u64() > Some(500), "{fit}");
        assert_eq!(fit["reach"]["unreached"], json!(1.0));
        assert_eq!(fit["error"], Value::Null);
        assert_eq!(report["stages"][0]["name"], "fit", "its time is a stage");
    }
}

#[test]
fn an_empty_scene_reports_no_share() {
    for report in both(&Scene::new()) {
        let reach = &report["fit"]["reach"];
        assert_eq!(
            *reach,
            json!({ "points": 0, "unreached": null, "surfaces": null, "air": null })
        );
    }
}

#[test]
fn a_probe_bake_writes_how_well_they_fit() {
    let mut scene = six_levels::shooter();
    let at = scene.probes.add_probe(Vec3::new(3.0, 1.5, 10.0));
    scene.probes.set_manual(at, true);
    scene.lighting_settings.lightmaps.samples = 1;
    let path = scene_path("fit");
    let log = &mut BakeLog::off();
    crate::bake::probe::bake_scene_probes_at(&mut scene, Some(&path), log).expect("baked");
    let report = read(&path, Kind::Probes).expect("written");
    let share = report["fit"]["reach"]["unreached"].as_f64().expect("known");
    assert!(share > 0.5 && share < 1.0, "one probe, by hand: {share}");
    assert!(report["fit"]["error"]["p95"].as_f64() <= Some(8.0));
    let stages = report["stages"].as_array().expect("a list");
    let names: Vec<_> = stages.iter().map(|s| s["name"].clone()).collect();
    assert_eq!(names, ["trace", "fit level", "fit"]);
}

#[test]
fn all_that_moves_the_reflections_fit_moves_the_fingerprint() {
    let dir = std::path::PathBuf::from(super::scene_path("fit_keys")).with_extension("reflections");
    let print = |edit: fn(&mut rusty_scene::ReflectionProbe)| {
        let mut scene = super::reflections::rooms();
        scene.reflection_probes.edit(1, edit);
        super::reflections::measured(&scene, &dir)["inputFingerprint"].clone()
    };
    let same = print(|_| {});
    assert_eq!(same, print(|_| {}));
    assert_ne!(same, print(|p| p.box_projection = false), "projection");
    assert_ne!(same, print(|p| p.fallback = true), "fallback");
    assert_ne!(same, print(|p| p.blend_distance = 0.25), "blend distance");
    assert_ne!(same, print(|p| p.importance = 2), "importance");
}
