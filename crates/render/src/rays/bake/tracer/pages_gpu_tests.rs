//! A whole progressive bake on the GPU writes the pages the CPU's writes, within noise, after
//! the denoiser.

use super::chunk::Chunk;
use super::cornell::{cornell, settings, ALL};
use super::packing::MIN_CHUNK;
use super::{GpuTracer, INDIRECT_TOLERANCE};
use glam::Vec3;
use rusty_core::color::luminance;
use rusty_lighting::lightmap::{
    bake_progressive, bake_progressive_with, BakeProgress, BakeScene, Lightmap, Pass,
};
use rusty_scene::lighting::settings::{BakeSettings, Denoiser};

fn bake_settings(seed: u64) -> BakeSettings {
    BakeSettings {
        texels_per_unit: 3.0,
        max_lightmap_size: 16,
        samples_per_pass: 8,
        denoiser: Denoiser::Filter,
        ..settings(seed, 32, 3)
    }
}

fn cpu(s: &BakeScene, settings: &BakeSettings) -> Vec<Lightmap> {
    let mut sink = |_: Pass, _: Vec<Lightmap>| {};
    let progress = BakeProgress::default();
    bake_progressive(s, settings, &progress, None, &mut sink).expect("not cancelled")
}

/// Every map's colour, its luminance's mean and worst gap over the brightest texel of all.
fn page_gap(want: &[Lightmap], got: &[Lightmap]) -> (f32, f32) {
    assert_eq!(want.len(), got.len());
    let texels =
        |maps: &[Lightmap]| -> Vec<Vec3> { maps.iter().flat_map(|m| m.texels()).collect() };
    let (a, b) = (texels(want), texels(got));
    assert_eq!(a.len(), b.len());
    let peak = a.iter().map(|t| luminance(*t)).fold(0.0, f32::max);
    assert!(peak > 0.0, "the box is lit");
    let gaps: Vec<f32> = (a.iter().zip(&b))
        .map(|(x, y)| (luminance(*x) - luminance(*y)).abs() / peak)
        .collect();
    let mean = gaps.iter().sum::<f32>() / gaps.len() as f32;
    (mean, gaps.iter().copied().fold(0.0, f32::max))
}

#[test]
fn gpu_a_whole_progressive_bake_writes_the_cpus_pages_within_noise() {
    let Some(r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let s = cornell(ALL);
    let settings = bake_settings(19);
    let mut tracer = GpuTracer::new((&r.device, &r.queue), &s, &settings).expect("fits");
    let progress = BakeProgress::default();
    let mut sink = |_: Pass, _: Vec<Lightmap>| {};
    let got = bake_progressive_with(&s, &settings, &progress, (None, &mut sink), &mut tracer)
        .expect("not cancelled");
    assert!(tracer.failure().is_none());
    let want = cpu(&s, &settings);
    let (mean, worst) = page_gap(&want, &got);
    let (seeds_mean, seeds_worst) = page_gap(&want, &cpu(&s, &bake_settings(20)));
    eprintln!(
        "pages, GPU against CPU: mean {mean:.2e}, worst {worst:.2e}; two CPU seeds: mean \
         {seeds_mean:.2e}, worst {seeds_worst:.2e}"
    );
    assert!(
        mean <= INDIRECT_TOLERANCE.0 && worst <= INDIRECT_TOLERANCE.1,
        "{mean} {worst}"
    );
    let flags = |m: &[Lightmap]| -> Vec<_> {
        m.iter()
            .map(|m| (m.entity, m.size, m.is_directional(), m.is_masked()))
            .collect()
    };
    assert_eq!(flags(&want), flags(&got));
    let masks = |m: &[Lightmap]| -> Vec<_> { m.iter().flat_map(|m| m.masks()).collect() };
    let flips = (masks(&want).iter().zip(&masks(&got)))
        .filter(|(a, b)| a.x != b.x)
        .count();
    assert!(
        flips <= super::gpu_tests::MASK_FLIPS,
        "{flips} mask texels differ"
    );
}

#[test]
fn gpu_a_bake_sent_in_the_smallest_chunks_writes_the_same_bits() {
    let Some(r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let s = cornell(ALL);
    let settings = bake_settings(23);
    let bake = |small: bool| -> Vec<u32> {
        let mut tracer = GpuTracer::new((&r.device, &r.queue), &s, &settings).expect("fits");
        if small {
            tracer.direct.chunk = MIN_CHUNK;
            tracer.gather.chunk = Chunk::new(MIN_CHUNK);
        }
        let progress = BakeProgress::default();
        let mut sink = |_: Pass, _: Vec<Lightmap>| {};
        let maps = bake_progressive_with(&s, &settings, &progress, (None, &mut sink), &mut tracer);
        let maps = maps.expect("not cancelled");
        assert!(maps.iter().map(|m| m.covered()).sum::<usize>() > 4 * MIN_CHUNK);
        let texels = maps
            .iter()
            .flat_map(|m| m.texels())
            .flat_map(|t| t.to_array());
        texels.map(f32::to_bits).collect()
    };
    assert_eq!(bake(false), bake(true));
}
