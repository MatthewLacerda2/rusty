//! Several loaded scenes' pages as one array, each scene's at the layers its entries name: a
//! smaller page sits in its layer's corner, read through `PageInfo::scale`.

use crate::gpu::ops::CountedEncoder as _;
use std::rc::Rc;

use super::upload::{create, fits, LightmapArray};
use crate::gpu::ops::{CountedQueue as _, Writes};

/// A part's pages already on the GPU: `layers` of `array` from `first`.
#[derive(Clone)]
pub(super) struct Source {
    pub array: Rc<LightmapArray>,
    pub first: u32,
    pub edge: u32,
    pub layers: u32,
    pub levels: u32,
}

impl Source {
    pub fn of(array: Rc<LightmapArray>) -> Self {
        let ((edge, layers), levels) = (array.shape, array.texture.mip_level_count());
        Self {
            array,
            first: 0,
            edge,
            layers,
            levels,
        }
    }
}

pub(super) struct Slot {
    pub at: u32,
    pub pages: u32,
    pub source: Option<Source>,
}

pub(super) struct Composed {
    pub array: Rc<LightmapArray>,
    pub placed: Vec<bool>,
}

/// The array `compose` would make; `None` with no source.
pub(super) struct Size {
    pub format: wgpu::TextureFormat,
    pub levels: u32,
    pub layers: u32,
    pub bytes: u64,
}

pub(super) fn size(slots: &[Slot], edge: u32) -> Option<Size> {
    let sources = slots.iter().filter_map(|s| s.source.as_ref());
    let format = sources.clone().next()?.array.texture.format();
    let levels = sources.map(|s| s.levels);
    let levels = levels.max().unwrap_or(1).min(edge.max(1).ilog2() + 1);
    let layers: u32 = slots.iter().map(|s| s.pages).sum::<u32>().max(1);
    let level_bytes = |m: u32| u64::from((edge >> m).max(1)).pow(2) * texel_bytes(format);
    let bytes = (0..levels).map(level_bytes).sum::<u64>() * u64::from(layers);
    Some(Size {
        format,
        levels,
        layers,
        bytes,
    })
}

/// `fill` writes a slot left out (a shadowmask reading lit).
pub(super) fn compose(
    device: &wgpu::Device,
    (queue, staging): Writes,
    slots: &[Slot],
    edge: u32,
    fill: Option<u8>,
) -> Result<Option<Composed>, String> {
    let Some(Size {
        format,
        levels,
        layers,
        bytes,
    }) = size(slots, edge)
    else {
        return Ok(None);
    };
    fits(&device.limits(), edge, layers as usize, bytes)?;
    let target = create(device, format, edge, layers, levels);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("Lightmap Compose"),
    });
    let mut placed = Vec::with_capacity(slots.len());
    for slot in slots {
        let fits = |s: &&Source| {
            s.array.texture.format() == format && s.edge <= edge && s.layers == slot.pages
        };
        let Some(source) = slot.source.as_ref().filter(fits) else {
            if let Some(byte) = fill.filter(|_| slot.pages > 0) {
                fill_layers(queue, staging, &target, (slot.at, slot.pages), byte);
            }
            placed.push(false);
            continue;
        };
        copy(&mut encoder, source, (&target, slot.at, slot.pages));
        placed.push(true);
    }
    queue.counted_submit([encoder.finish()]);
    let array = LightmapArray { bytes, ..target };
    Ok(Some(Composed {
        array: Rc::new(array),
        placed,
    }))
}

/// Past the source's mip chain, its last level.
fn copy(
    encoder: &mut wgpu::CommandEncoder,
    source: &Source,
    (target, at, pages): (&LightmapArray, u32, u32),
) {
    let (from, to) = (&source.array.texture, &target.texture);
    let last = source.levels.max(1) - 1;
    let own = wgpu::Extent3d {
        width: source.edge,
        height: source.edge,
        depth_or_array_layers: 1,
    };
    for m in 0..to.mip_level_count() {
        let level = m.min(last);
        let size = own.mip_level_size(level, wgpu::TextureDimension::D2);
        let room = to.size().mip_level_size(m, wgpu::TextureDimension::D2);
        let format = from.format();
        let physical = size.physical_size(format);
        let room = room.physical_size(format);
        let extent = wgpu::Extent3d {
            width: physical.width.min(room.width),
            height: physical.height.min(room.height),
            depth_or_array_layers: pages,
        };
        let texel = |texture, mip_level, z| wgpu::TexelCopyTextureInfo {
            texture,
            mip_level,
            origin: wgpu::Origin3d { x: 0, y: 0, z },
            aspect: wgpu::TextureAspect::All,
        };
        encoder.counted_copy_texture_to_texture(
            texel(from, level, source.first),
            texel(to, m, at),
            extent,
        );
    }
}

fn fill_layers(
    queue: &wgpu::Queue,
    staging: &crate::gpu::ops::Staging,
    target: &LightmapArray,
    (at, pages): (u32, u32),
    byte: u8,
) {
    let texture = &target.texture;
    let bpp = texel_bytes(texture.format()) as u32;
    for m in 0..texture.mip_level_count() {
        let size = texture.size().mip_level_size(m, wgpu::TextureDimension::D2);
        let extent = wgpu::Extent3d {
            depth_or_array_layers: pages,
            ..size
        };
        let bytes = vec![byte; (size.width * size.height * bpp * pages) as usize];
        queue.counted_write_texture(
            staging,
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: m,
                origin: wgpu::Origin3d { x: 0, y: 0, z: at },
                aspect: wgpu::TextureAspect::All,
            },
            &bytes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size.width * bpp),
                rows_per_image: Some(size.height),
            },
            extent,
        );
    }
}

fn texel_bytes(format: wgpu::TextureFormat) -> u64 {
    let (w, h) = format.block_dimensions();
    let block = format.block_copy_size(None).unwrap_or(4);
    u64::from(block) / u64::from(w * h).max(1)
}
