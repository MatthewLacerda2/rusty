//! Near-black faces through the BC6H encode.

use glam::Vec3;

use super::capture_tests::ENCODER_LIMIT;
use super::room_tests::{lit_room, read_slot, update, RES};
use super::scratch::{face_view, Scratch};
use crate::gpu::ops::CountedQueue as _;
use crate::ibl::cubemap::CUBE_FORMAT;
use crate::ibl::reflection_prefilter::source::decode_face;
use crate::readback::read_mip_bytes;
use crate::test_gpu::slow::{limit_unless_required, skip_past};
use crate::{CubemapFace, Renderer};
use rusty_asset::lightmap_page::to_rgba16f;

/// The smallest half float.
const TINIEST: f32 = 1.0 / (1 << 24) as f32;
/// The most a channel may be off, linear light (lavapipe: 2.9e-5, and 2.5e-4 on rough mips,
/// whose blocks mix the faces' colours).
const CAPTURED: f32 = 4e-5;
const ROUGH: f32 = 3e-4;
/// Over the brightest channel given (lavapipe: 7.3e-5).
const BRIGHTER: f32 = 1e-4;
/// Of the brightest channel.
const DIM: f32 = 0.01;

/// Each face's texel at `t`, 0 to 1 across the face.
fn near_black(face: CubemapFace, t: f32) -> Vec3 {
    match face {
        CubemapFace::PosX => Vec3::ZERO,
        CubemapFace::NegX => Vec3::X * TINIEST,
        CubemapFace::PosY => Vec3::splat(1e-3 * t),
        CubemapFace::NegY => Vec3::new(1.0, 0.1, 0.01) * 1e-3 * t,
        CubemapFace::PosZ => Vec3::new(2e-5, 5e-5, 1e-5),
        CubemapFace::NegZ => Vec3::new(1e-3, 4e-4, 2e-4),
    }
}

fn capture(r: &Renderer, scratch: &mut Scratch) {
    let extent = wgpu::Extent3d {
        width: RES,
        height: RES,
        depth_or_array_layers: 1,
    };
    for face in CubemapFace::ALL {
        let at = |i: u32| near_black(face, (i % RES) as f32 / (RES - 1) as f32);
        let texels: Vec<Vec3> = (0..RES * RES).map(at).collect();
        let rendered = r.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Near-black Face"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let rows = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(RES * 8),
            rows_per_image: None,
        };
        (r.queue).write_texture(rendered.as_image_copy(), &to_rgba16f(&texels), rows, extent);
        let mut encoder = r.device.create_command_encoder(&Default::default());
        let views = (
            &rendered.create_view(&Default::default()),
            &face_view(&scratch.cube, 0, face as u32),
        );
        let on = (&r.device, &mut encoder, &r.gpu_timer);
        scratch.passes.mirror(on, views, RES);
        r.queue.counted_submit([encoder.finish()]);
    }
    scratch.done = [true; 6];
}

/// What the encoder was given: the captured mip 0, the prefiltered mips under it.
fn given(r: &Renderer, level: u32, face: u32) -> Vec<Vec3> {
    let scratch = r.realtime_probes.scratch.as_ref().expect("allocated");
    let (texture, mip) = match level {
        0 => (&scratch.cube, 0),
        _ => (&scratch.rough, level - 1),
    };
    let size = RES >> level;
    let at = (texture, mip, face);
    decode_face(&read_mip_bytes(&r.device, &r.queue, at, (size, size), 8))
}

#[test]
fn gpu_near_black_faces_come_back_near_black() {
    skip_past(
        ("BC6H encoding", limit_unless_required(ENCODER_LIMIT)),
        |ran| {
            let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
                return;
            };
            r.reflection_probes.force_bc6h(&r.device);
            if r.reflection_probes.format() != CUBE_FORMAT {
                return;
            }
            let scene = lit_room();
            update(&mut r, &scene);
            ran.once_idle(&r.device);
            let mut scratch = r.realtime_probes.scratch.take().expect("allocated");
            capture(&r, &mut scratch);
            r.realtime_probes.scratch = Some(scratch);
            assert!(r.finish_realtime_probe(0));
            r.update_reflection_probes(&scene, Vec3::ZERO);
            let [shown, _] = r.realtime_probes.keys(0);
            let slot = r.reflection_probes.slot(&shown, RES).expect("resident");
            check(&r, slot);
        },
    );
}

fn check(r: &Renderer, slot: (u32, u32)) {
    for level in 0..4 {
        let back = read_slot(r, slot, level);
        for face in CubemapFace::ALL {
            let (given, back) = (given(r, level, face as u32), &back[face as usize]);
            let (mut off, mut lit) = (0.0f32, 0.0f32);
            for (want, got) in given.iter().zip(back) {
                off = off.max((*want - *got).abs().max_element());
                lit = lit.max(got.max_element());
            }
            let brightest = given.iter().map(|c| c.max_element()).fold(0.0, f32::max);
            let near = if level == 0 { CAPTURED } else { ROUGH };
            assert!(off < near, "mip {level} {face:?} is {off} off");
            assert!(
                lit < brightest + BRIGHTER,
                "mip {level} {face:?}: {brightest} went in, {lit} came out"
            );
        }
    }
    let face = CubemapFace::NegZ;
    let (want, got) = (
        near_black(face, 0.0),
        read_slot(r, slot, 0)[face as usize][0],
    );
    let off = (want - got).abs().max_element();
    assert!(off < want.x * DIM, "dim light keeps its colour: {got}");
}
