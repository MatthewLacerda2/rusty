//! A bake on its own device: the estimate over what it takes, and a lost device's reason.

use super::{BakeAdapter, Faults, VramEstimate};
use crate::rays::bake::tracer::cornell::{cornell, ALL};
use crate::rays::bake::tracer::GpuTracer;
use rusty_lighting::lightmap::{BakeProgress, Lightmap, Pass, PassSink};
use rusty_scene::lighting::settings::{BakeSettings, Denoiser};

fn settings() -> BakeSettings {
    BakeSettings {
        texels_per_unit: 2.0,
        max_lightmap_size: 32,
        samples: 4,
        samples_per_pass: 1,
        bounces: 1,
        denoiser: Denoiser::None,
        ..Default::default()
    }
}

fn adapter() -> Option<BakeAdapter> {
    let found = BakeAdapter::find();
    assert!(found.is_some() || !crate::gpu_required(), "no adapter");
    found
}

fn bake(on: &BakeAdapter, lose_at: Option<u32>) -> Result<Option<Vec<Lightmap>>, String> {
    let mut sink = |_: Pass, _: Vec<Lightmap>| {};
    let progress = BakeProgress::default();
    let on_box = cornell(ALL);
    on.bake(&on_box, &settings(), &progress, (None, &mut sink), lose_at)
}

#[test]
fn gpu_a_lost_device_ends_the_bake_with_its_reason_at_any_pass() {
    let Some(on) = adapter() else { return };
    let maps = bake(&on, None).expect("no fault").expect("not cancelled");
    assert!(!maps.is_empty());
    for pass in [0, 2] {
        let why = bake(&on, Some(pass)).expect_err("the device is gone");
        assert!(why.contains("lost"), "{why}");
    }
}

/// Whoever cancelled may be waiting to end the process, so no pass is asked for.
#[test]
fn gpu_a_bake_cancelled_before_its_first_pass_never_reaches_it() {
    let Some(on) = adapter() else { return };
    let mut sink = |_: Pass, _: Vec<Lightmap>| {};
    let progress = BakeProgress::default();
    progress.cancel();
    let to = (None, &mut sink as &mut dyn PassSink);
    let baked = on.bake(&cornell(ALL), &settings(), &progress, to, Some(0));
    assert!(matches!(baked, Ok(None)), "{:?}", baked.err());
}

#[test]
fn gpu_an_error_no_call_returns_is_kept_and_the_first_one_wins() {
    let Some(on) = adapter() else { return };
    let made = pollster::block_on(crate::setup::headless::bake_device(&on.adapter));
    let (device, _queue) = made.expect("a device");
    let faults = Faults::default();
    faults.watch(&device);
    assert_eq!(faults.check(), Ok(()));
    let past = device.limits().max_buffer_size.saturating_add(4);
    let _refused = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: past,
        usage: wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    });
    let first = faults.first().expect("a buffer past the limit is refused");
    faults.note("a later one".into());
    assert_eq!(faults.first(), Some(first));
}

#[test]
fn gpu_the_estimate_is_over_what_the_allocator_took() {
    let Some(on) = adapter() else { return };
    assert!(on.facts().vram.is_some_and(|v| v.total > 0), "{on:?}");
    let made = pollster::block_on(crate::setup::headless::bake_device(&on.adapter));
    let (device, queue) = made.expect("a device");
    let took = || device.generate_allocator_report().expect("Vulkan reports");
    let before = took().total_allocated_bytes;
    let (scene, settings) = (cornell(ALL), settings());
    let tracer = GpuTracer::new((&device, &queue), &scene, &settings).expect("fits");
    let report = took();
    let bytes = report.total_allocated_bytes - before;
    let estimate = VramEstimate::of(&scene, &settings);
    let buffers = estimate.peak() - estimate.device;
    eprintln!(
        "took {bytes} of {buffers}, reserved {}",
        report.total_reserved_bytes
    );
    assert!(bytes > estimate.texels / 2, "{bytes}: {estimate:?}");
    assert!(bytes <= buffers, "{bytes}: {estimate:?}");
    assert!(report.total_reserved_bytes <= estimate.peak());
    drop(tracer);
}
