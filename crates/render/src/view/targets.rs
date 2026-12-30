use crate::gpu::memory::TargetTexture;
use crate::gpu::ops::CountedDevice as _;
use crate::gpu::DEPTH_FORMAT;

pub(super) fn create_depth(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> (TargetTexture, wgpu::TextureView) {
    let texture = device.counted_target(&wgpu::TextureDescriptor {
        label: Some("View Depth Texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    (texture, view)
}

pub(super) fn create_color_target(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    width: u32,
    height: u32,
) -> (TargetTexture, wgpu::TextureFormat) {
    let alias = format.remove_srgb_suffix();
    let (aliased, plain) = ([alias], []);
    let desc = |view_formats| wgpu::TextureDescriptor {
        label: Some("View Colour Target"),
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
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats,
    };
    // A device that rejects the non-sRGB view format gets a plain target;
    // its UI then blends in linear.
    if alias != format {
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let texture = device.counted_target(&desc(&aliased));
        if pollster::block_on(scope.pop()).is_none() {
            return (texture, alias);
        }
    }
    (device.counted_target(&desc(&plain)), format)
}
