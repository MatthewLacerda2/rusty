//! A texture re-made with its top levels left out, copied on the GPU from the one it replaces.

use crate::gpu::ops::{CountedDevice as _, CountedEncoder as _, CountedQueue as _};
use crate::gpu::textures::finalize_texture;
use crate::{GpuTexture, Renderer};
use rusty_asset::texture_import::variance::VarianceTable;

/// One frame's shrinks, recorded together. wgpu keeps every encoder it had in flight at once,
/// and NVIDIA's driver keeps each one's largest recording: an encoder a shrink let the frame's
/// passes land in a hundred of them, about 2 MB of host memory each.
#[derive(Default)]
pub(super) struct Copies(Option<wgpu::CommandEncoder>);

impl Copies {
    pub(super) fn send(self, queue: &wgpu::Queue) {
        if let Some(encoder) = self.0 {
            queue.counted_submit([encoder.finish()]);
        }
    }
}

impl Renderer {
    /// `by` more top levels left out than `tex` has, filled once `copies` is sent.
    pub(super) fn shrunk(&self, copies: &mut Copies, tex: &GpuTexture, by: u32) -> GpuTexture {
        let old = &tex.texture;
        let format = old.format();
        let size = old.size().mip_level_size(by, wgpu::TextureDimension::D2);
        let levels = old.mip_level_count() - by;
        let view_formats = sibling(format);
        let new = self.device.counted_texture(&wgpu::TextureDescriptor {
            label: Some("Streamed Texture"),
            size,
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: old.usage(),
            view_formats: view_formats.as_slice(),
        });
        let encoder = (copies.0)
            .get_or_insert_with(|| self.device.create_command_encoder(&Default::default()));
        for mip in 0..levels {
            let extent = size.mip_level_size(mip, wgpu::TextureDimension::D2);
            encoder.counted_copy_texture_to_texture(
                at(old, mip + by),
                at(&new, mip),
                extent.physical_size(format),
            );
        }
        let sampler = (tex.sampler.clone(), tex.filter);
        let data = format.remove_srgb_suffix();
        let mut made = finalize_texture(
            &self.device,
            &self.texture_layout,
            (new, data),
            sampler,
            Some("Streamed Texture"),
        );
        made.source_size = tex.source_size;
        made.single_channel = tex.single_channel;
        made.deep_normal = tex.deep_normal;
        made.signed_normal = tex.signed_normal;
        made.normal_variance = tex.normal_variance.map(|t| shift(t, by));
        made.mips = tex.mips.map(|m| m.dropping(by));
        made.content = std::rc::Rc::clone(&tex.content);
        made
    }
}

fn shift(table: VarianceTable, by: u32) -> VarianceTable {
    rusty_asset::texture_import::shift_variance(table, by)
}

/// The view format a streamed upload allows besides its own: its sRGB twin.
fn sibling(format: wgpu::TextureFormat) -> Vec<wgpu::TextureFormat> {
    let twins = [format.remove_srgb_suffix(), format.add_srgb_suffix()];
    twins.into_iter().filter(|&f| f != format).take(1).collect()
}

fn at(texture: &wgpu::Texture, mip_level: u32) -> wgpu::TexelCopyTextureInfo<'_> {
    wgpu::TexelCopyTextureInfo {
        texture,
        mip_level,
        origin: wgpu::Origin3d::ZERO,
        aspect: wgpu::TextureAspect::All,
    }
}
