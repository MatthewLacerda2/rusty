//! The GPU tracer's direct half equals the CPU's within noise, per light shape.

use super::compare::{gap, varied};
use super::scenes::{crate_box, grid, scene, settings, shapes};
use super::{GpuTracer, DIRECT_TOLERANCE};
use glam::Vec3;
use rusty_lighting::lightmap::{direct_texels, TexelLight, TexelPoint};

/// Texels whose shadowmask differs: a shadow ray grazing the crate's edge may fall either way
/// in two traversals. None differ on lavapipe; a desktop GPU's `sin`, `cos` and `sqrt` may tip one.
pub(super) const MASK_FLIPS: usize = 6;

fn cpu(
    s: &rusty_lighting::lightmap::BakeScene,
    seed: u64,
    texels: &[(u32, TexelPoint)],
) -> Vec<TexelLight> {
    let wide: Vec<_> = texels.iter().map(|&(m, p)| (m as u64, p)).collect();
    direct_texels(s, &settings(seed), &wide)
}

#[test]
fn gpu_each_light_shapes_direct_light_matches_the_cpus() {
    let Some(r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let texels = grid();
    for (name, shape) in shapes() {
        let s = scene(shape);
        let gpu = GpuTracer::new((&r.device, &r.queue), &s, &settings(7)).expect("fits");
        let (got, want) = (gpu.trace(&texels), cpu(&s, 7, &texels));
        assert!(varied(&want), "{name}: the crate shadows part of the floor");
        let g = gap(&want, &got);
        eprintln!(
            "{name}: GPU against CPU: mean {:.2e}, worst {:.2e}, dir {:.2e}, masks {}",
            g.mean, g.worst, g.dir, g.masks
        );
        let (mean, worst) = DIRECT_TOLERANCE;
        assert!(
            g.mean <= mean && g.worst <= worst && g.dir <= worst,
            "{name}: {g:?}"
        );
        assert!(g.masks <= MASK_FLIPS, "{name}: {g:?}");
        assert!(
            got.iter().all(|t| t.valid) && want.iter().all(|t| t.valid),
            "{name}"
        );
    }
}

#[test]
fn gpu_a_buried_texel_and_one_past_the_backface_tolerance_are_invalid_on_both() {
    let Some(r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let mut s = scene(shapes()[1].1);
    s.meshes.push(crate_box(
        Vec3::new(2.0, -1.0, 2.0),
        Vec3::new(3.0, 1.0, 3.0),
    ));
    let at = |index: u32, position: Vec3| {
        (
            0,
            TexelPoint {
                index,
                position,
                normal: Vec3::Y,
                first: 0,
            },
        )
    };
    let texels = [
        at(0, Vec3::new(2.5, 0.0, 2.5)),
        at(1, Vec3::new(-2.5, -0.5, -2.5)),
        at(2, Vec3::new(-2.5, 0.0, -2.5)),
    ];
    let gpu = GpuTracer::new((&r.device, &r.queue), &s, &settings(3)).expect("fits");
    let (got, want) = (gpu.trace(&texels), cpu(&s, 3, &texels));
    let valid = |l: &[TexelLight]| l.iter().map(|t| t.valid).collect::<Vec<_>>();
    assert_eq!(
        valid(&want),
        [false, false, true],
        "inside the box, under the floor, on it"
    );
    assert_eq!(valid(&got), valid(&want));
    assert_eq!(got[0].mask, TexelLight::INSIDE.mask);
}

#[test]
fn gpu_two_runs_of_one_scene_and_seed_are_bit_equal() {
    let Some(r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let s = scene(shapes()[3].1);
    let bits = |l: Vec<TexelLight>| {
        let one = |t: &TexelLight| [t.direct.to_array(), t.direct_dir.to_array()].concat();
        l.iter()
            .flat_map(one)
            .chain(l.iter().flat_map(|t| t.mask.to_array()))
            .map(f32::to_bits)
            .collect::<Vec<_>>()
    };
    let run = || {
        GpuTracer::new((&r.device, &r.queue), &s, &settings(9))
            .expect("fits")
            .trace(&grid())
    };
    assert_eq!(bits(run()), bits(run()));
}

#[test]
fn gpu_a_scene_without_lights_or_texels_traces_dark_and_empty() {
    let Some(r) = crate::test_gpu::headless_or_skip(8, 8) else {
        return;
    };
    let mut s = scene(shapes()[0].1);
    s.lights.clear();
    let gpu = GpuTracer::new((&r.device, &r.queue), &s, &settings(1)).expect("fits");
    assert!(gpu.trace(&[]).is_empty());
    let lit = gpu.trace(&grid());
    assert!(lit
        .iter()
        .all(|t| t.valid && t.direct == Vec3::ZERO && t.mask == glam::Vec4::ONE));
}
