use super::setup::WireframePasses;
use super::ID_FORMAT;
use crate::gpu::ops::CountedDevice as _;

/// A view's ID target and its depth, kept while the view's size holds.
pub(crate) struct WireframeTargets {
    size: (u32, u32),
    _textures: [crate::gpu::memory::TargetTexture; 2],
    pub(super) ids: wgpu::TextureView,
    pub(super) depth: wgpu::TextureView,
    pub(super) group: wgpu::BindGroup,
}

impl WireframeTargets {
    pub(crate) fn matches(&self, width: u32, height: u32) -> bool {
        self.size == (width, height)
    }

    pub(super) fn new(
        device: &wgpu::Device,
        passes: &WireframePasses,
        width: u32,
        height: u32,
    ) -> Self {
        let target = |label, format| {
            let texture = device.counted_target(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            (texture, view)
        };
        let (ids_texture, ids) = target("Wireframe Ids", ID_FORMAT);
        let (depth_texture, depth) = target("Wireframe Depth", crate::gpu::DEPTH_FORMAT);
        Self {
            size: (width, height),
            group: passes.lines_group(device, &ids),
            _textures: [ids_texture, depth_texture],
            ids,
            depth,
        }
    }
}
