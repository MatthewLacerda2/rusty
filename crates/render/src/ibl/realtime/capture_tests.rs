use std::time::Duration;

use glam::Vec3;

use super::mode_tests::lamp_off;
use super::room_tests::{lit_room, read_slot, update, update_in_steps, RES};
use crate::ibl::cubemap::{parse_ktx2_cubemap_mips, CUBE_FORMAT};
use crate::ibl::cubemap_capture::CaptureLens;
use crate::ibl::faces::CubemapFace;
use crate::ibl::reflection_prefilter::source::decode_face;
use crate::ibl::reflection_prefilter::TEXEL_BYTES;
use crate::test_gpu::slow::{limit_unless_required, skip_past};
use crate::Renderer;
use rusty_scene::{ReflectionProbe, Scene};

/// `[mip][face]`, decoded from the file or taken before encoding.
fn baked(r: &mut Renderer, scene: &Scene, encoded: bool) -> Vec<Vec<Vec<Vec3>>> {
    let probe: &ReflectionProbe = &scene.reflection_probes.probes[0];
    let mips = match encoded {
        true => {
            let bytes = r.bake_reflection(scene, probe, RES).bytes;
            parse_ktx2_cubemap_mips(&bytes)
                .expect("parses")
                .decoded()
                .mips
        }
        false => {
            let lens = CaptureLens {
                near: probe.near_clip,
                far: probe.far_clip,
                shadows: probe.shadows,
            };
            let (capture, _) = r.capture_reflection_cubemap(scene, probe.position, RES, lens);
            let cube = r.prefilter_gpu(&capture);
            cube.mips.into_iter().map(|faces| faces.concat()).collect()
        }
    };
    (mips.iter().enumerate())
        .map(|(level, bytes)| {
            let len = ((RES >> level).max(1).pow(2)) as usize * TEXEL_BYTES;
            bytes.chunks_exact(len).map(decode_face).collect()
        })
        .collect()
}

fn off(a: &[Vec3], b: &[Vec3]) -> f32 {
    let diff: f32 = a
        .iter()
        .zip(b)
        .map(|(x, y)| (*x - *y).abs().element_sum())
        .sum();
    let size: f32 = b.iter().map(|y| y.abs().element_sum()).sum();
    diff / size.max(1e-6)
}

// A face's mean difference over its mean, GPU path to bake. BC6H, by the GPU and CPU encoders'
// rounding (lavapipe: at most 0.0013); half floats, by the mip chains' (lavapipe: 0.0005).
const ENCODED: f32 = 0.01;
const UNENCODED: f32 = 0.01;

type Update = fn(&mut Renderer, &Scene) -> (u32, u32);

fn check(mut r: Renderer, encoded: bool, update: Update) {
    let scene = lit_room();
    let slot = update(&mut r, &scene);
    let baked = baked(&mut r, &scene, encoded);
    let tolerance = if encoded { ENCODED } else { UNENCODED };
    for level in 0..4 {
        let live = read_slot(&r, slot, level);
        for face in 0..6 {
            let d = off(&live[face], &baked[level as usize][face]);
            assert!(d < tolerance, "mip {level} face {face} is {d} off the bake");
        }
    }
}

/// lavapipe compiles the encoder in 2 to 3 minutes on CI's runners and past nextest's 300 s kill
/// on some cloud containers.
pub(super) const ENCODER_LIMIT: Duration = Duration::from_secs(60);

#[test]
fn gpu_a_realtime_capture_matches_the_bake_per_face_and_mip() {
    skip_past(
        ("BC6H encoding", limit_unless_required(ENCODER_LIMIT)),
        |ran| {
            let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
                return;
            };
            r.reflection_probes.force_bc6h(&r.device);
            let format = r.reflection_probes.format();
            // A darker room, so a face the second update leaves out keeps blocks that are off.
            let mut dark = lit_room();
            lamp_off(&mut dark);
            update(&mut r, &dark);
            ran.once_idle(&r.device);
            // Again, into the other half, by the encoder kept from the first, a step a frame.
            let sliced = |r: &mut Renderer, scene: &Scene| update_in_steps(r, scene);
            check(r, format == CUBE_FORMAT, sliced);
        },
    );
}

#[test]
fn gpu_an_uncompressed_array_takes_the_capture_as_it_is() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.reflection_probes.force_uncompressed();
    check(r, false, update);
}

#[test]
fn gpu_a_realtime_capture_sees_what_the_bake_leaves_out() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    r.reflection_probes.force_uncompressed();
    let mut scene = lit_room();
    let cube = scene.world.find_by_name("Cube").expect("the room's cube");
    scene.world.set_static(cube, false);
    scene.world.transform_mut(cube).unwrap().position = Vec3::new(0.0, 0.0, 3.0);
    let slot = update(&mut r, &scene);
    let (live, baked) = (read_slot(&r, slot, 0), baked(&mut r, &scene, false));
    let at = |face: CubemapFace| face as usize;
    let d = off(
        &live[at(CubemapFace::PosZ)],
        &baked[0][at(CubemapFace::PosZ)],
    );
    assert!(
        d > 0.05,
        "the moving cube shows only in the realtime capture: {d}"
    );
    let d = off(
        &live[at(CubemapFace::NegZ)],
        &baked[0][at(CubemapFace::NegZ)],
    );
    assert!(d < UNENCODED, "a face that does not see it matches: {d}");
}
