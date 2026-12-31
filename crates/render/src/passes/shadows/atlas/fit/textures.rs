use super::super::{ShadowAtlas, STAND_IN};
use super::AtlasSize;
use crate::gpu::ops::{CountedDevice as _, CountedEncoder as _};

impl ShadowAtlas {
    /// A made atlas of another size is made again, empty.
    pub(in crate::passes::shadows) fn resize(&mut self, size: AtlasSize) {
        self.size = size;
        self.hold(self.is_made());
    }

    /// Makes the atlas, or lets it go for a stand-in of one texel.
    pub(in crate::passes::shadows) fn hold(&mut self, made: bool) {
        let extent = if made { self.size.extent() } else { STAND_IN };
        if [self.texture.width(), self.texture.height()] == extent {
            return;
        }
        self.make(extent);
        self.invalidate();
    }

    pub(in crate::passes::shadows) fn is_made(&self) -> bool {
        self.texture.width() != STAND_IN[0]
    }

    /// Another size, whose tiles stay where they were, their static casters with them. `free` is
    /// what the card has left: with no room for both atlases the old one goes first, so every
    /// tile is baked again.
    pub(in crate::passes::shadows) fn refit(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        size: AtlasSize,
        free: u64,
    ) {
        self.slots.refit(size);
        if size.bytes() > free {
            self.texture.destroy();
            self.static_texture.destroy();
            let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
            return self.resize(size);
        }
        let kept = {
            let [new, old] = [size, self.size].map(AtlasSize::extent);
            [new[0].min(old[0]), new[1].min(old[1])]
        };
        self.size = size;
        let from = self.blit.source();
        self.make(size.extent());
        self.static_tiles.keep_within(kept);
        self.clean_tiles.clear();
        let mut pass = whole_pass(encoder, &self.static_view);
        pass.set_viewport(0.0, 0.0, kept[0] as f32, kept[1] as f32, 0.0, 1.0);
        self.blit.copy_from(&mut pass, &from);
    }

    fn make(&mut self, extent: [u32; 2]) {
        let ([texture, static_texture], views) = depth_textures(&self.device, extent);
        (self.texture, self.static_texture) = (texture, static_texture);
        [self.view, self.static_view] = views;
        self.blit.read(&self.device, &self.static_view);
        self.fresh = true;
    }
}

/// Cleared to the far plane.
fn whole_pass<'a>(
    encoder: &'a mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
) -> wgpu::RenderPass<'a> {
    encoder.counted_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("Shadow Atlas Refit Pass"),
        color_attachments: &[],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(wgpu::Operations {
                // lint: allow(depth-direction) a shadow map keeps ordinary depth, its own short range
                load: wgpu::LoadOp::Clear(1.0),
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}

/// The active atlas and the static one.
pub(in crate::passes::shadows::atlas) fn depth_textures(
    device: &wgpu::Device,
    extent: [u32; 2],
) -> ([wgpu::Texture; 2], [wgpu::TextureView; 2]) {
    let textures =
        ["Shadow Atlas", "Shadow Atlas Static"].map(|l| depth_texture(device, l, extent));
    let view = |t: &wgpu::Texture| t.create_view(&wgpu::TextureViewDescriptor::default());
    let views = [view(&textures[0]), view(&textures[1])];
    (textures, views)
}

fn depth_texture(device: &wgpu::Device, label: &str, [width, height]: [u32; 2]) -> wgpu::Texture {
    device.counted_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Depth32Float,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}
