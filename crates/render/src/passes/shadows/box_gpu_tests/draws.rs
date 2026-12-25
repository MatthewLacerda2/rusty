pub(super) fn target(
    device: &wgpu::Device,
    size: u32,
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    use wgpu::TextureUsages as Usage;
    device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: match format {
            wgpu::TextureFormat::Rgba8Unorm => Usage::RENDER_ATTACHMENT | Usage::COPY_SRC,
            _ => Usage::RENDER_ATTACHMENT | Usage::TEXTURE_BINDING,
        },
        view_formats: &[],
    })
}

pub(super) fn pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    (entry, colour): (&str, bool),
) -> wgpu::RenderPipeline {
    let depth = wgpu::DepthStencilState {
        format: wgpu::TextureFormat::Depth32Float,
        depth_write_enabled: Some(true),
        depth_compare: Some(wgpu::CompareFunction::Always),
        stencil: Default::default(),
        bias: Default::default(),
    };
    let targets = [Some(wgpu::TextureFormat::Rgba8Unorm.into())];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: wgpu::VertexState {
            module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: if colour { &targets } else { &[] },
        }),
        primitive: Default::default(),
        depth_stencil: (!colour).then_some(depth),
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

pub(super) fn draw(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::RenderPipeline,
    (target, group): (&wgpu::Texture, Option<&wgpu::BindGroup>),
) {
    let view = target.create_view(&Default::default());
    let colour = [Some(wgpu::RenderPassColorAttachment {
        view: &view,
        depth_slice: None,
        resolve_target: None,
        ops: Default::default(),
    })];
    let depth = wgpu::RenderPassDepthStencilAttachment {
        view: &view,
        depth_ops: Some(wgpu::Operations {
            load: wgpu::LoadOp::Clear(0.0),
            store: wgpu::StoreOp::Store,
        }),
        stencil_ops: None,
    };
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        color_attachments: if group.is_some() { &colour } else { &[] },
        depth_stencil_attachment: group.is_none().then_some(depth),
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    if let Some(group) = group {
        pass.set_bind_group(0, group, &[]);
    }
    pass.draw(0..3, 0..1);
}
