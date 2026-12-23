//! Bakes a GPU cannot take, whole: past the machine's RAM, past the GPU's largest buffer, and
//! one with nothing to trace while the GPU is busy.

use super::gpu_tests::{adapter, blocking, job, on};
use super::pretend::{self, busy_gpu, Pretend};
use crate::bake::denoise::{self, device::DeviceKind};
use crate::bake::lightmap::fits::{here, Held};
use crate::bake::lightmap::tests::{scene, scene_path};
use crate::bake::lightmap::{
    bake_scene_lightmaps, gather_bake_input, BakeOutcome, LightmapBakeJob,
};
use crate::memory::Machine;
use rusty_scene::lighting::settings::{BakeSettings, Denoiser, Lightmapper};

/// Under `pretend`, `Auto` bakes on the CPU because of `why`, blocking and in the background.
fn auto_bakes_on_the_cpu(name: &str, pretend: Pretend, why: &str) {
    pretend::set(pretend);
    let (_, report) = blocking(name, &on(Lightmapper::Auto)).unwrap();
    assert_eq!(report["lightmapper"]["ran"], "CPU", "{report}");
    let said = report["lightmapper"]["why"].as_str().unwrap();
    assert!(said.contains(why), "{said}");
    let (outcome, _, ran) = job(&format!("{name}_job"), on(Lightmapper::Auto));
    assert_eq!(outcome, BakeOutcome::Baked(1));
    assert!(
        ran.starts_with("lightmapper CPU") && ran.contains(why),
        "{ran}"
    );
}

#[test]
fn gpu_a_bake_only_the_cpu_holds_in_ram_runs_there_under_auto() {
    if !adapter() {
        return;
    }
    let input = gather_bake_input(&scene().0);
    let total = here(&input, &on(Lightmapper::Auto), Held::Gpu).peak() - 1;
    let machine = Machine {
        available: total,
        total,
    };
    let tight = Pretend {
        real: true,
        machine: Some(machine),
        ..Default::default()
    };
    auto_bakes_on_the_cpu("unfit_ram", tight, "of RAM");
    let why = blocking("unfit_ram_gpu", &on(Lightmapper::Gpu)).unwrap_err();
    assert!(
        why.contains("this machine has in all") && why.contains("\"CPU\", which holds less"),
        "{why}"
    );
}

#[test]
fn gpu_a_scene_past_the_gpus_largest_buffer_never_starts_there() {
    if !adapter() {
        return;
    }
    let small = Pretend {
        real: true,
        buffer: Some(64),
        ..Default::default()
    };
    auto_bakes_on_the_cpu("unfit_buffer", small, "in one buffer");
    let why = blocking("unfit_buffer_gpu", &on(Lightmapper::Gpu)).unwrap_err();
    assert!(why.contains("in one buffer"), "{why}");
}

#[test]
fn gpu_with_no_mesh_to_lightmap_a_busy_gpu_refuses_nothing() {
    if !busy_gpu() {
        return;
    }
    let path = scene_path("unfit_none");
    for lightmapper in [Lightmapper::Auto, Lightmapper::Gpu] {
        let settings = on(lightmapper);
        let (mut scene, floor, _) = scene();
        let refused = bake_scene_lightmaps(&mut scene, Some(&path), &settings);
        assert!(refused.unwrap_err().contains("GPU memory"), "the floor's");
        // The ball asks for a lightmap and has no UVs for one; the crate moves.
        scene.world.set_static(floor, false);
        let none = bake_scene_lightmaps(&mut scene, Some(&path), &settings);
        assert_eq!(none, Ok(0), "{lightmapper:?}");
        let ask = Default::default();
        let job = LightmapBakeJob::start(&mut scene, Some(&path), settings, None, ask);
        let why = job.expect("not refused").ran().to_string();
        assert!(why.contains("no mesh takes a lightmap"), "{why}");
    }
}

#[test]
fn gpu_the_estimate_counts_the_denoiser_only_where_oidn_takes_the_gpu() {
    if !busy_gpu() || denoise::available().is_err() {
        return;
    }
    // OIDN's CPU device stands in for a GPU's; none stands in for a CPU-only library.
    let (gpu, cpu_only): (&[_], &[_]) = (&[DeviceKind::Cpu], &[]);
    for (denoiser, devices, counted) in [
        (Denoiser::Oidn, gpu, true),
        (Denoiser::Oidn, cpu_only, false),
        (Denoiser::Filter, gpu, false),
    ] {
        pretend::set(Pretend {
            denoiser: Some(devices),
            ..pretend::now()
        });
        let settings = BakeSettings {
            denoiser,
            ..on(Lightmapper::Gpu)
        };
        let why = blocking("unfit_denoiser", &settings).unwrap_err();
        assert_eq!(why.contains("the denoiser "), counted, "{why}");
    }
}
