//! Which device a whole bake's denoise ran on, as its report says it.

use super::gpu_tests::{adapter, blocking, on, LOST};
use super::pretend;
use crate::bake::denoise;
use crate::bake::lightmap::tests::{scene, scene_path};
use crate::bake::lightmap::LightmapBakeJob;
use crate::bake::report::{read, Kind};
use rusty_scene::lighting::settings::{BakeSettings, Denoiser, Lightmapper};

#[test]
fn gpu_a_bakes_report_says_which_device_denoised_and_why_not_the_gpus() {
    if !adapter() || denoise::available().is_err() {
        return;
    }
    let oidn = |lightmapper| BakeSettings {
        denoiser: Denoiser::Oidn,
        ..on(lightmapper)
    };
    let (_, report) = blocking("backend_oidn", &oidn(Lightmapper::Gpu)).unwrap();
    let said = &report["denoise"];
    // A machine with no GPU device of OIDN's says why; one with says nothing.
    match said["fallback"].as_str() {
        Some(why) => assert!(said["device"] == "CPU" && why.contains("CUDA"), "{said}"),
        None => assert_eq!(said["device"], "GPU", "{said}"),
    }
    // The editor's background bake, which lends its denoiser by a path of its own.
    let (mut scene, path) = (scene().0, scene_path("backend_oidn_job"));
    let settings = oidn(Lightmapper::Gpu);
    let ask = Default::default();
    let mut job = LightmapBakeJob::start(&mut scene, Some(&path), settings, None, ask).unwrap();
    while job.poll(&mut scene).is_none() {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    let report = read(&path, Kind::Lightmaps).unwrap();
    assert_eq!(report["denoise"]["device"], said["device"], "{report}");
    assert_eq!(report["denoise"]["fallback"], said["fallback"], "{report}");

    pretend::set(LOST);
    let (_, lost) = blocking("backend_oidn_lost", &oidn(Lightmapper::Auto)).unwrap();
    let said = &lost["denoise"];
    assert!(
        said["device"] == "CPU" && said["fallback"].is_null(),
        "{said}"
    );
}
