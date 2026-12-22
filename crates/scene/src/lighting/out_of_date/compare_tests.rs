use std::collections::BTreeMap;

use super::compare::{diff, report};
use super::{BakedInputs, OutOfDate, Print, SceneInputs};

struct Now<'a> {
    meshes: &'a BTreeMap<u32, Print>,
    lights: &'a BTreeMap<u32, Print>,
    scene: SceneInputs,
    adds: bool,
}

/// The watch's answer in one go: every entity judged against the record.
fn compare(recorded: &BakedInputs, now: &Now<'_>, name: &dyn Fn(u32) -> String) -> OutOfDate {
    let Some(baked) = &recorded.scene else {
        return OutOfDate::default();
    };
    let meshes = diff(&recorded.meshes, now.meshes, now.adds);
    let lights = diff(&recorded.lights, now.lights, now.adds);
    report((Some(baked), &now.scene), [&meshes, &lights], name)
}

fn scene_inputs() -> SceneInputs {
    SceneInputs {
        settings: Default::default(),
        diffuse_model: Default::default(),
        mixed_lighting_mode: Default::default(),
        environment: 1,
    }
}

fn prints(rows: &[(u32, u64, u64)]) -> BTreeMap<u32, Print> {
    let row = |&(id, pose, shape): &(u32, u64, u64)| (id, Print { pose, shape });
    rows.iter().map(row).collect()
}

fn name(id: u32) -> String {
    format!("#{id}")
}

#[test]
fn moves_changes_adds_and_removals_are_counted_by_kind() {
    let recorded = BakedInputs {
        scene: Some(scene_inputs()),
        meshes: prints(&[(1, 0, 0), (2, 0, 0), (3, 0, 0), (4, 0, 0)]),
        lights: prints(&[(9, 0, 0)]),
    };
    let meshes = prints(&[(1, 5, 0), (2, 6, 0), (3, 5, 5), (7, 0, 0)]);
    let lights = prints(&[(9, 1, 0)]);
    let mut now = Now {
        meshes: &meshes,
        lights: &lights,
        scene: scene_inputs(),
        adds: true,
    };
    now.scene.settings.bounces = 2;
    let report = compare(&recorded, &now, &name);
    assert_eq!(
        report.summary(),
        "1 static mesh added, 1 static mesh changed, 2 static meshes moved, \
         1 static mesh removed, 1 light moved, bounces 5 → 2"
    );
    now.adds = false;
    let without = compare(&recorded, &now, &name);
    assert!(
        !without.summary().contains("added"),
        "several scenes loaded: no adds"
    );
}

#[test]
fn nothing_is_out_of_date_without_a_record_or_a_difference() {
    let (meshes, lights) = (prints(&[(1, 0, 0)]), BTreeMap::new());
    let now = Now {
        meshes: &meshes,
        lights: &lights,
        scene: scene_inputs(),
        adds: true,
    };
    let unrecorded = BakedInputs::default();
    assert!(
        compare(&unrecorded, &now, &name).is_empty(),
        "never recorded"
    );
    let same = BakedInputs {
        scene: Some(scene_inputs()),
        meshes: meshes.clone(),
        lights: lights.clone(),
    };
    let report = compare(&same, &now, &name);
    assert_eq!((report.is_empty(), report.line("a.scene")), (true, None));
}

#[test]
fn the_order_only_knobs_and_the_lightmapper_are_not_compared() {
    let recorded = BakedInputs {
        scene: Some(scene_inputs()),
        ..BakedInputs::default()
    };
    let none = BTreeMap::new();
    let mut now = Now {
        meshes: &none,
        lights: &none,
        scene: scene_inputs(),
        adds: true,
    };
    now.scene.settings.samples_per_pass = 1;
    now.scene.settings.prioritize_view = !now.scene.settings.prioritize_view;
    now.scene.settings.lightmapper = crate::lighting::settings::Lightmapper::Cpu;
    assert!(compare(&recorded, &now, &name).is_empty());
}

#[test]
fn filter_radius_counts_unless_the_denoiser_is_none() {
    use crate::lighting::settings::Denoiser;
    let mut recorded = BakedInputs {
        scene: Some(scene_inputs()),
        ..BakedInputs::default()
    };
    let none = BTreeMap::new();
    let mut now = Now {
        meshes: &none,
        lights: &none,
        scene: scene_inputs(),
        adds: true,
    };
    now.scene.settings.filter_radius = 0;
    assert_eq!(
        compare(&recorded, &now, &name).summary(),
        "filterRadius 3 → 0",
        "the Gaussian runs after OIDN too"
    );
    recorded.scene.as_mut().unwrap().settings.denoiser = Denoiser::None;
    now.scene.settings.denoiser = Denoiser::None;
    assert!(
        compare(&recorded, &now, &name).is_empty(),
        "no denoiser reads no radius"
    );
}
