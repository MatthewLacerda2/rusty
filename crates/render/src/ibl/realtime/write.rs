//! A finished capture into its slot: copied into an `Rgba16Float` array, or encoded for a BC6H
//! one by the GPU twin of the encoder the bake runs on the CPU.

use std::ops::Range;

use block_compression::{BC6HSettings, CompressionVariant, GpuBlockCompressor};

use super::scratch::{face_view, mip_view, Bc6h, Scratch};
use crate::gpu::ops::{CountedDevice as _, CountedEncoder as _};
use crate::ibl::cubemap::CUBE_FORMAT;
use crate::ibl::reflection_prefilter::mip_count;
use crate::timing::{GpuPass, GpuTimer};

/// `lightmap_page::blocks`' settings.
const BC6H: CompressionVariant = CompressionVariant::BC6H(BC6HSettings::very_fast());
const BLOCK: u32 = 16;

type Gpu<'a> = (&'a wgpu::Device, &'a wgpu::Queue);

/// Every level of the finished cube into its slot: the blocks `encode` wrote, or for a
/// half-float array the captured texels as they are.
pub(super) fn into_slot(
    encoder: &mut wgpu::CommandEncoder,
    scratch: &Scratch,
    (array, (slot, shift)): (&wgpu::Texture, (u32, u32)),
) {
    let to = |level: u32| (level + shift, 6 * slot);
    if array.format() != CUBE_FORMAT {
        for level in 0..mip_count(scratch.size) {
            let (texture, mip) = level_source(scratch, level);
            copy_level(
                encoder,
                (texture, mip),
                (array, to(level)),
                scratch.size >> level,
            );
        }
        return;
    }
    let blocks = &scratch.bc6h.as_ref().expect("encode built it").blocks;
    let mut offset = 0;
    for level in 0..mip_count(scratch.size) {
        let across = (scratch.size >> level).max(1).div_ceil(4);
        for face in 0..6 {
            let (mip, layer) = to(level);
            copy_blocks(
                encoder,
                (blocks, offset),
                (array, mip, layer + face),
                across,
            );
            offset += u64::from(across * across * BLOCK);
        }
    }
}

fn level_source(scratch: &Scratch, level: u32) -> (&wgpu::Texture, u32) {
    match level {
        0 => (&scratch.cube, 0),
        _ => (&scratch.rough, level - 1),
    }
}

fn copy_level(
    encoder: &mut wgpu::CommandEncoder,
    (from, mip): (&wgpu::Texture, u32),
    (array, (to_mip, layer)): (&wgpu::Texture, (u32, u32)),
    size: u32,
) {
    let at = |texture, mip_level, z| wgpu::TexelCopyTextureInfo {
        texture,
        mip_level,
        origin: wgpu::Origin3d { x: 0, y: 0, z },
        aspect: wgpu::TextureAspect::All,
    };
    let extent = wgpu::Extent3d {
        width: size.max(1),
        height: size.max(1),
        depth_or_array_layers: 6,
    };
    encoder.counted_copy_texture_to_texture(at(from, mip, 0), at(array, to_mip, layer), extent);
}

/// The faces `tasks` names (`6 * level + face`), into blocks laid out mip by mip, face by
/// face, as `into_slot` copies them.
pub(super) fn encode(
    gpu: Gpu,
    (encoder, timer): (&mut wgpu::CommandEncoder, &GpuTimer),
    scratch: &mut Scratch,
    tasks: Range<usize>,
) {
    let base = scratch.size;
    let bc6h = scratch.bc6h.get_or_insert_with(|| bc6h_parts(gpu, base));
    if tasks.is_empty() {
        return;
    }
    let mut small = 0;
    let mut offset = 0;
    for level in 0..mip_count(base) {
        let size = (base >> level).max(1);
        let (texture, mip) = match level {
            0 => (&scratch.cube, 0),
            _ => (&scratch.rough, level - 1),
        };
        let first = small * 6;
        let across = size.div_ceil(4);
        for face in 0..6 {
            let at = offset;
            offset += u64::from(across * across * BLOCK);
            if !tasks.contains(&((6 * level + face) as usize)) {
                continue;
            }
            let (edge, at) = (across * 4, Some(at as u32));
            if face == 0 {
                let blocks = match size < 4 {
                    true => pad_layers(&bc6h.pad, first),
                    false => mip_view(&bc6h.whole, level),
                };
                let views = (&mip_view(texture, mip), &blocks);
                (scratch.passes).blocks((gpu.0, encoder, timer), views, edge);
            }
            let view = match size < 4 {
                true => face_view(&bc6h.pad, 0, first + face),
                false => face_view(&bc6h.whole, level, face),
            };
            (bc6h.compressor).add_compression_task(BC6H, &view, edge, edge, &bc6h.blocks, None, at);
        }
        small += u32::from(size < 4);
    }
    let mut pass = encoder.counted_compute_pass(&wgpu::ComputePassDescriptor {
        label: Some("Realtime Probe BC6H"),
        timestamp_writes: timer.compute_writes(GpuPass::RealtimeProbes),
    });
    bc6h.compressor.compress(&mut pass);
}

fn pad_layers(pad: &wgpu::Texture, first: u32) -> wgpu::TextureView {
    pad.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        base_array_layer: first,
        array_layer_count: Some(6),
        ..Default::default()
    })
}

/// A row short of wgpu's 256-byte alignment is copied alone, which takes any length.
fn copy_blocks(
    encoder: &mut wgpu::CommandEncoder,
    (blocks, offset): (&wgpu::Buffer, u64),
    (array, mip, layer): (&wgpu::Texture, u32, u32),
    across: u32,
) {
    let row = across * BLOCK;
    let whole = row.is_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let copies = match whole {
        true => vec![(0, across)],
        false => (0..across).map(|r| (r, 1)).collect(),
    };
    for (first, rows) in copies {
        let from = wgpu::TexelCopyBufferInfo {
            buffer: blocks,
            layout: wgpu::TexelCopyBufferLayout {
                offset: offset + u64::from(first * row),
                bytes_per_row: whole.then_some(row),
                rows_per_image: whole.then_some(rows),
            },
        };
        let to = wgpu::TexelCopyTextureInfo {
            texture: array,
            mip_level: mip,
            origin: wgpu::Origin3d {
                x: 0,
                y: first * 4,
                z: layer,
            },
            aspect: wgpu::TextureAspect::All,
        };
        let extent = wgpu::Extent3d {
            width: across * 4,
            height: rows * 4,
            depth_or_array_layers: 1,
        };
        encoder.counted_copy_buffer_to_texture(from, to, extent);
    }
}

fn bc6h_parts((device, queue): Gpu, size: u32) -> Bc6h {
    let levels = mip_count(size);
    let small = (0..levels).filter(|&l| (size >> l).max(1) < 4).count() as u32;
    let source = |edge: u32, layers: u32, mips: u32| {
        device.counted_texture(&wgpu::TextureDescriptor {
            label: Some("Realtime Probe BC6H Source"),
            size: wgpu::Extent3d {
                width: edge,
                height: edge,
                depth_or_array_layers: layers,
            },
            mip_level_count: mips,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    };
    let whole = source(size.max(4), 6, (levels - small).max(1));
    let pad = source(4, 6 * small.max(1), 1);
    let bytes: u64 = (0..levels)
        .map(|l| u64::from((size >> l).max(1).div_ceil(4).pow(2) * BLOCK * 6))
        .sum();
    let blocks = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Realtime Probe Blocks"),
        size: bytes,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let compressor = GpuBlockCompressor::new(device.clone(), queue.clone());
    Bc6h {
        compressor,
        whole,
        pad,
        blocks,
    }
}
