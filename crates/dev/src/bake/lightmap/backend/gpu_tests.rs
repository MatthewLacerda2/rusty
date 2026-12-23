//! Whole bakes through the choice: on the GPU, and back on the CPU when it is lost.

use super::pretend::{self, Pretend};
use crate::bake::lightmap::tests::{quick, scene, scene_path};
use crate::bake::lightmap::{bake_scene_lightmaps, BakeOutcome, LightmapBakeJob};
use crate::bake::report::{read, Kind};
use rusty_render::rays::bake::backend::BakeAdapter;
use rusty_scene::lighting::settings::{BakeSettings, Lightmapper};
use rusty_scene::Scene;
use serde_json::Value;

pub(super) fn on(lightmapper: Lightmapper) -> BakeSettings {
    BakeSettings {
        lightmapper,
        samples_per_pass: 2,
        ..quick()
    }
}

pub(super) fn adapter() -> bool {
    let found = BakeAdapter::find().is_some();
    assert!(found || !rusty_render::gpu_required(), "no adapter");
    found
}

pub(super) fn blocking(name: &str, settings: &BakeSettings) -> Result<(Vec<u8>, Value), String> {
    let mut scene = scene().0;
    let path = scene_path(name);
    bake_scene_lightmaps(&mut scene, Some(&path), settings)?;
    Ok(written(&scene, &path))
}

fn written(scene: &Scene, path: &str) -> (Vec<u8>, Value) {
    let page = std::fs::read(&scene.lightmaps.pages[0]).unwrap();
    (page, read(path, Kind::Lightmaps).unwrap())
}

pub(super) fn job(name: &str, settings: BakeSettings) -> (BakeOutcome, Vec<u8>, String) {
    let mut scene = scene().0;
    let path = scene_path(name);
    let ask = Default::default();
    let mut job = LightmapBakeJob::start(&mut scene, Some(&path), settings, None, ask).unwrap();
    let outcome = loop {
        job.show_preview(&mut scene);
        if let Some(outcome) = job.poll(&mut scene) {
            break outcome;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    };
    let page = match outcome {
        BakeOutcome::Baked(_) => {
            let (done, total) = job.progress();
            assert!(total > 0 && done == total, "{done} of {total}");
            written(&scene, &path).0
        }
        _ => Vec::new(),
    };
    (outcome, page, job.ran().to_string())
}

pub(super) const LOST: Pretend = Pretend {
    real: true,
    vram: None,
    buffer: None,
    machine: None,
    lose_at: Some(1),
    denoiser: None,
};

#[test]
fn gpu_the_gpu_setting_bakes_on_a_software_adapter_and_auto_does_not() {
    if !adapter() {
        return;
    }
    let (_, gpu) = blocking("backend_gpu", &on(Lightmapper::Gpu)).unwrap();
    assert_eq!(gpu["lightmapper"]["ran"], "GPU", "{gpu}");
    assert!(gpu["lightmapper"]["adapter"].is_string() && gpu["threads"] == "gpu");
    assert_eq!(
        gpu["meshes"][0]["seconds"],
        Value::Null,
        "not timed by mesh"
    );
    let (outcome, _, ran) = job("backend_gpu_job", on(Lightmapper::Gpu));
    assert_eq!(outcome, BakeOutcome::Baked(1));
    assert!(ran.starts_with("lightmapper GPU, "), "{ran}");

    let found = BakeAdapter::find().expect("found above");
    let software = found.facts().software;
    let (_, auto) = blocking("backend_auto", &on(Lightmapper::Auto)).unwrap();
    let want = if software { "CPU" } else { "GPU" };
    assert_eq!(auto["lightmapper"]["ran"], want, "{auto}");
    let why = auto["lightmapper"]["why"].as_str().unwrap();
    assert_eq!(why.contains("only a software adapter"), software, "{why}");
}

#[test]
fn gpu_under_auto_a_lost_gpu_bakes_the_cpus_pages_and_says_so() {
    if !adapter() {
        return;
    }
    let (cpu, _) = blocking("backend_cpu", &on(Lightmapper::Cpu)).unwrap();
    pretend::set(LOST);
    let (page, report) = blocking("backend_lost", &on(Lightmapper::Auto)).unwrap();
    assert_eq!(page, cpu, "the CPU's own bits");
    assert_eq!(report["lightmapper"]["ran"], "CPU");
    let why = report["lightmapper"]["why"].as_str().unwrap();
    assert!(why.contains("failed") && why.contains("lost"), "{why}");

    let (outcome, page, ran) = job("backend_lost_job", on(Lightmapper::Auto));
    assert_eq!(outcome, BakeOutcome::Baked(1));
    assert_eq!(page, cpu);
    assert!(
        ran.starts_with("lightmapper CPU") && ran.contains("lost"),
        "{ran}"
    );
}

#[test]
fn gpu_under_gpu_a_lost_gpu_fails_with_the_reason() {
    if !adapter() {
        return;
    }
    pretend::set(LOST);
    let why = blocking("backend_fails", &on(Lightmapper::Gpu)).unwrap_err();
    assert!(
        why.contains("failed on the GPU") && why.contains("lost"),
        "{why}"
    );
    let (outcome, ..) = job("backend_fails_job", on(Lightmapper::Gpu));
    let BakeOutcome::Failed(why) = outcome else {
        panic!("{outcome:?}")
    };
    assert!(why.contains("lost"), "{why}");
}
