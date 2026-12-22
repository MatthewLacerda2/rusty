//! A realtime cube has no file, so a re-plan moves it from the old array to the new one.

use super::super::upload::block_extent;
use super::slots::SlotTable;
use crate::gpu::ops::{CountedEncoder as _, CountedQueue as _};
use crate::ibl::cubemap::CubeShape;
use crate::ibl::realtime::is_key;

/// A realtime cube resident before a plan.
pub(super) struct Held {
    pub path: String,
    pub shape: CubeShape,
    pub slot: usize,
}

pub(super) fn held(table: &SlotTable, cubes: &[(&str, CubeShape)]) -> Vec<Held> {
    (cubes.iter())
        .filter(|(path, _)| is_key(path))
        .filter_map(|&(path, shape)| {
            let slot = table.slot_of(path)?;
            let path = path.to_string();
            Some(Held { path, shape, slot })
        })
        .collect()
}

/// Copies each cube's mips into `slot_of` its path; a mip's place follows the array's face.
pub(super) fn carry(
    (device, queue): (&wgpu::Device, &wgpu::Queue),
    (from, to): (&wgpu::Texture, &wgpu::Texture),
    cubes: &[Held],
    slot_of: impl Fn(&str) -> usize,
) {
    if cubes.is_empty() {
        return;
    }
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("Reflection Probe Carry"),
    });
    for cube in cubes {
        let at = |texture: &wgpu::Texture, slot: usize, level: u32| {
            let shift = (texture.width() / cube.shape.size).trailing_zeros();
            (level + shift, 6 * slot as u32)
        };
        for level in 0..cube.shape.mips {
            let size = block_extent(to.format(), (cube.shape.size >> level).max(1));
            let info = |texture, (mip_level, z)| wgpu::TexelCopyTextureInfo {
                texture,
                mip_level,
                origin: wgpu::Origin3d { x: 0, y: 0, z },
                aspect: wgpu::TextureAspect::All,
            };
            encoder.counted_copy_texture_to_texture(
                info(from, at(from, cube.slot, level)),
                info(to, at(to, slot_of(&cube.path), level)),
                wgpu::Extent3d {
                    width: size,
                    height: size,
                    depth_or_array_layers: 6,
                },
            );
        }
    }
    queue.counted_submit([encoder.finish()]);
}
