//! The CPU's device stands in for the GPU's where only the copy in and out is under test.

use std::cell::RefCell;

use glam::Vec3;

use super::{DeviceKind, Used};
use crate::bake::denoise::tests::oidn_or_skip;
use crate::bake::denoise::{library, Oidn};
use rusty_lighting::lightmap::{BakeProgress, LightmapDenoiser};
use rusty_script::scripting::ConsoleLogs;

const CPU_AS_GPU: [DeviceKind; 1] = [DeviceKind::Cpu];

fn noisy(side: u32) -> Vec<Vec3> {
    let mut state = 0x9e37_79b9_u32;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        state as f32 / u32::MAX as f32 - 0.5
    };
    (0..side * side)
        .map(|_| Vec3::splat(0.6 + next()))
        .collect()
}

fn cleaned(oidn: &Oidn, side: u32, directional: bool) -> Vec<Vec3> {
    let mut image = noisy(side);
    oidn.denoise(&mut image, side, directional, 1)
        .expect("denoised");
    image
}

fn warnings(of: impl FnOnce()) -> Vec<String> {
    rusty_logging::init_for_tests();
    let console = RefCell::new(ConsoleLogs::default());
    rusty_logging::forward(&console);
    of();
    rusty_logging::forward(&console)
}

#[test]
fn copying_to_and_from_a_device_gives_the_shared_images_bytes() {
    let Some(plain) = oidn_or_skip() else { return };
    let copied = Oidn::default();
    copied.gpu.want(&CPU_AS_GPU);
    // A small chart, whose filter is kept, and one past it, each way.
    for (side, directional) in [(64, false), (64, true), (192, false), (64, false)] {
        assert_eq!(
            cleaned(&copied, side, directional),
            cleaned(&plain, side, directional),
            "{side} {directional}"
        );
    }
    let on_gpu = Used {
        gpu: true,
        fallback: None,
    };
    assert_eq!(copied.used(), on_gpu);
    assert_eq!(copied.spent().0, 3, "every chart but the directions");
}

#[test]
fn with_no_gpu_device_the_cpu_cleans_the_same_bytes_and_one_line_says_why() {
    let Some(plain) = oidn_or_skip() else { return };
    let wanted = Oidn::default().on_gpu();
    let mut images = Vec::new();
    let said = warnings(|| images = vec![cleaned(&wanted, 64, false), cleaned(&wanted, 64, false)]);
    let used = wanted.used();
    // A machine with a GPU device has nothing to fall back from.
    let Some(why) = used.fallback else {
        assert!(used.gpu);
        return;
    };
    assert!(
        !used.gpu && why.contains("CUDA") && why.contains("HIP"),
        "{why}"
    );
    assert_eq!(images, vec![cleaned(&plain, 64, false); 2]);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("on the CPU") && said[0].contains(&why),
        "{said:?}"
    );
}

#[test]
fn a_device_that_fails_mid_bake_is_left_for_the_cpus() {
    let Some(plain) = oidn_or_skip() else { return };
    let oidn = Oidn::default();
    oidn.gpu.want(&CPU_AS_GPU);
    cleaned(&oidn, 64, false);
    let said = warnings(|| {
        let mut short = vec![Vec3::ONE; 10];
        assert!(oidn.denoise(&mut short, 64, false, 1).is_err());
    });
    let used = oidn.used();
    assert!(!used.gpu && used.fallback.is_some(), "{used:?}");
    assert!(said.iter().any(|l| l.contains("not the GPU")), "{said:?}");
    assert_eq!(cleaned(&oidn, 64, false), cleaned(&plain, 64, false));
}

#[test]
fn a_bake_begun_again_on_the_cpu_takes_its_denoise_with_it() {
    let oidn = std::sync::Arc::new(Oidn::default().on_gpu());
    assert!(oidn.used().gpu);
    BakeProgress::default()
        .with_denoiser(oidn.clone())
        .restart();
    assert_eq!(oidn.used(), Used::default());
}

#[test]
fn the_estimates_row_is_what_the_device_holds() {
    let Some(api) = oidn_or_skip().and_then(|_| library().ok()) else {
        return;
    };
    let row = |side| super::vram(Some(api), &CPU_AS_GPU, side);
    let scratch = (super::ffi::SCRATCH_MB as u64) << 20;
    // Two images of 12 bytes a texel beside the scratch, which stops growing once OIDN tiles.
    for side in [1024, 2048, 4096] {
        let images = u64::from(side) * u64::from(side) * 24;
        assert_eq!(row(side), super::DEVICE + scratch + images, "{side}");
    }
    assert!(super::DEVICE < row(256) && row(256) < row(1024));
}

#[test]
fn with_no_library_or_gpu_device_the_estimate_has_no_row() {
    assert_eq!(super::vram(None, &CPU_AS_GPU, 4096), 0);
    let Some(api) = oidn_or_skip().and_then(|_| library().ok()) else {
        return;
    };
    assert_eq!(super::vram(Some(api), &[], 4096), 0);
}
