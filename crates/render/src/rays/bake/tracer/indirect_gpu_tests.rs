//! The GPU tracer's finished light equals the CPU's within noise: bounces, the sky and an
//! emissive surface, every `TexelLight` field.

use super::compare::{gap, indirect_gap, Gap};
use super::cornell::{cornell, floor, settings, Lit, ALL};
use super::{GpuTracer, DIRECT_TOLERANCE, INDIRECT_TOLERANCE};
use rusty_lighting::lightmap::{traced_texels, BakeScene, TexelLight};
use rusty_scene::lighting::settings::BakeSettings;

const SAMPLES: u32 = 64;

fn cpu(s: &BakeScene, settings: &BakeSettings) -> Vec<TexelLight> {
    let wide: Vec<_> = floor().into_iter().map(|(m, p)| (m as u64, p)).collect();
    traced_texels(s, settings, &wide)
}

fn within(name: &str, g: Gap, (mean, worst): (f32, f32)) {
    eprintln!(
        "{name}: mean {:.2e}, worst {:.2e}, dir {:.2e}, masks {}",
        g.mean, g.worst, g.dir, g.masks
    );
    assert!(
        g.mean <= mean && g.worst <= worst && g.dir <= worst,
        "{name}: {g:?}"
    );
}

/// Every field of `got` against `want`: both halves, the mask and validity.
fn matches(name: &str, want: &[TexelLight], got: &[TexelLight], direct: bool) {
    let lit = want
        .iter()
        .filter(|t| t.indirect != glam::Vec3::ZERO)
        .count();
    assert!(
        lit == want.len(),
        "{name}: every floor texel sees bounced light"
    );
    within(
        &format!("{name} indirect"),
        indirect_gap(want, got),
        INDIRECT_TOLERANCE,
    );
    if direct {
        let g = gap(want, got);
        within(&format!("{name} direct"), g, DIRECT_TOLERANCE);
        assert!(g.masks <= super::gpu_tests::MASK_FLIPS, "{name}: {g:?}");
    }
    let valid = |l: &[TexelLight]| l.iter().map(|t| t.valid).collect::<Vec<_>>();
    assert_eq!(valid(want), valid(got), "{name}");
}

fn gpu(r: &crate::Renderer, s: &BakeScene, settings: &BakeSettings) -> Vec<TexelLight> {
    let mut tracer = GpuTracer::new((&r.device, &r.queue), s, settings).expect("fits");
    tracer.traced(&floor())
}

#[test]
fn gpu_the_cornell_box_at_one_and_three_bounces_matches_the_cpu() {
    let Some(r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let s = cornell(ALL);
    for bounces in [1, 3] {
        let settings = settings(11, SAMPLES, bounces);
        let (want, got) = (cpu(&s, &settings), gpu(&r, &s, &settings));
        matches(&format!("{bounces} bounces"), &want, &got, true);
    }
}

#[test]
fn gpu_the_sky_alone_and_an_emissive_panel_alone_match_the_cpu() {
    let Some(r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let only = |sky: bool| Lit {
        lamp: false,
        panel: !sky,
        sky,
    };
    for (name, lit) in [("sky", only(true)), ("panel", only(false))] {
        let s = cornell(lit);
        let settings = settings(13, SAMPLES, 3);
        let (want, got) = (cpu(&s, &settings), gpu(&r, &s, &settings));
        assert!(got.iter().all(|t| t.direct == glam::Vec3::ZERO), "{name}");
        matches(name, &want, &got, false);
    }
}

#[test]
fn gpu_two_runs_of_the_cornell_box_are_bit_equal() {
    let Some(r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let s = cornell(ALL);
    let settings = settings(17, 32, 3);
    let bits = |l: Vec<TexelLight>| -> Vec<u32> {
        let fields = |t: &TexelLight| {
            let v = [t.indirect, t.indirect_dir, t.direct, t.direct_dir];
            let mut out: Vec<f32> = v.iter().flat_map(|v| v.to_array()).collect();
            out.extend(t.mask.to_array());
            out
        };
        l.iter().flat_map(fields).map(f32::to_bits).collect()
    };
    let (a, b) = (gpu(&r, &s, &settings), gpu(&r, &s, &settings));
    assert!(a.iter().any(|t| t.indirect != glam::Vec3::ZERO));
    assert_eq!(bits(a), bits(b));
}

#[test]
fn gpu_vertex_colours_tint_the_bounce_as_the_cpus() {
    let Some(r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let mut s = cornell(ALL);
    let settings = settings(19, SAMPLES, 3);
    let plain = cpu(&s, &settings);
    for mesh in &mut s.meshes {
        mesh.runs.iter_mut().for_each(|r| r.vertex_colors = true);
        mesh.colors = vec![
            [255, 26, 0, 255],
            [0, 230, 26, 0],
            [26, 0, 255, 9],
            [255; 4],
        ];
    }
    let (want, got) = (cpu(&s, &settings), gpu(&r, &s, &settings));
    let moved = indirect_gap(&plain, &want).mean;
    assert!(
        moved > 1.5 * INDIRECT_TOLERANCE.0,
        "the colours show: {moved}"
    );
    matches("vertex colours", &want, &got, true);
    for mesh in &mut s.meshes {
        mesh.runs.iter_mut().for_each(|r| r.vertex_colors = false);
    }
    let ignored = gpu(&r, &s, &settings);
    matches("ignored vertex colours", &plain, &ignored, true);
}
