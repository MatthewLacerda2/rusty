use super::cubemap::{
    parse_ktx2_cubemap_mips, CubeShape, CubemapMips, CubemapTexture, Refusal, CUBE_FORMAT,
};
use super::reflection_prefilter::TEXEL_BYTES;
use crate::IblGpu;
use rusty_gpu::ops::{CountedDevice as _, CountedQueue as _};

/// The cube at `path`, of the shape its header said, as an array of `format` holds it.
pub fn load(
    gpu: IblGpu,
    path: &str,
    (expect, format): (CubeShape, wgpu::TextureFormat),
) -> Result<CubemapTexture, Refusal> {
    let bytes = std::fs::read(path).map_err(|_| "it cannot be read")?;
    let data = parse_ktx2_cubemap_mips(&bytes)?;
    if data.shape() != expect {
        return Err("it changed shape since its header was read");
    }
    let data = match format {
        CUBE_FORMAT => data,
        _ => data.decoded(),
    };
    Ok(upload(gpu, path, &data))
}

fn upload(gpu: IblGpu, label: &str, data: &CubemapMips) -> CubemapTexture {
    let texture = gpu.device.counted_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: data.size,
            height: data.size,
            depth_or_array_layers: 6,
        },
        mip_level_count: data.mips.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: data.format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    for (level, bytes) in data.mips.iter().enumerate() {
        let level_size = (data.size >> level).max(1);
        write_level(gpu, &texture, level as u32, level_size, bytes);
    }
    CubemapTexture {
        texture,
        size: data.size,
    }
}

fn write_level(gpu: IblGpu, texture: &wgpu::Texture, level: u32, size: u32, bytes: &[u8]) {
    let format = texture.format();
    let (extent, rows) = (
        block_extent(format, size),
        size.div_ceil(block_edge(format)),
    );
    let row_bytes = rows * format.block_copy_size(None).unwrap_or(TEXEL_BYTES as u32);
    let (queue, staging) = gpu.writes;
    queue.counted_write_texture(
        staging,
        wgpu::TexelCopyTextureInfo {
            texture,
            mip_level: level,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        bytes,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(row_bytes),
            rows_per_image: Some(rows),
        },
        wgpu::Extent3d {
            width: extent,
            height: extent,
            depth_or_array_layers: 6,
        },
    );
}

fn block_edge(format: wgpu::TextureFormat) -> u32 {
    format.block_dimensions().0
}

/// wgpu copies a BC mip under 4×4 at its physical size, rounded up to whole blocks.
pub(crate) fn block_extent(format: wgpu::TextureFormat, size: u32) -> u32 {
    size.next_multiple_of(block_edge(format))
}

#[cfg(test)]
#[path = "upload_tests.rs"]
pub(crate) mod upload_tests;
