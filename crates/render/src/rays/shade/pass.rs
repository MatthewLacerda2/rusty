use super::array::formats;
use crate::gpu::bind_entry as entry;
use crate::gpu::fullscreen::Fullscreen;
use crate::gpu::layout_entries::{sampler_entry, storage_entry, texture_entry, uniform_entry};
use crate::gpu::ops::{CountedDevice as _, CountedEncoder as _};
use crate::gpu::pipelines::LazyPipeline;
use crate::gpu::shaders::ShaderRegistry;

/// The shading group's layout, and the pass that packs a map into its array.
pub(crate) struct ShadePasses {
    pub(crate) layout: wgpu::BindGroupLayout,
    source: wgpu::BindGroupLayout,
    /// One per [`formats`].
    resample: [LazyPipeline; 2],
}

fn shade_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    use crate::gpu::layout_entries::seen_by;
    let d2a = wgpu::TextureViewDimension::D2Array;
    let stages = wgpu::ShaderStages::FRAGMENT | wgpu::ShaderStages::COMPUTE;
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Ray Shade Layout"),
        entries: &[
            uniform_entry(0, stages),
            storage_entry(1, stages),
            storage_entry(2, stages),
            texture_entry(3, d2a),
            texture_entry(4, d2a),
            sampler_entry(5),
            texture_entry(6, d2a),
            storage_entry(7, stages),
            sampler_entry(8),
            texture_entry(10, wgpu::TextureViewDimension::Cube),
            texture_entry(11, wgpu::TextureViewDimension::CubeArray),
            storage_entry(12, stages),
        ]
        .map(|e| seen_by(e, stages)),
    })
}

fn resample_pipeline(
    device: &wgpu::Device,
    shader: wgpu::ShaderModule,
) -> (wgpu::BindGroupLayout, [LazyPipeline; 2]) {
    let source = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("Ray Maps Resample Layout"),
        entries: &[
            texture_entry(0, wgpu::TextureViewDimension::D2),
            sampler_entry(1),
        ],
    });
    let resample_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("Ray Maps Resample Pipeline Layout"),
        bind_group_layouts: &[Some(&source)],
        immediate_size: 0,
    });
    let resample = formats().map(|target| {
        let (shader, resample_layout) = (shader.clone(), resample_layout.clone());
        LazyPipeline::new(device, move |device| {
            Fullscreen {
                label: "Ray Maps Resample Pipeline",
                shader: &shader,
                layout: &resample_layout,
                vs: "vs_fullscreen",
                fs: "fs_resample",
            }
            .colour(device, &[Some(target.into())])
        })
    });
    (source, resample)
}

impl ShadePasses {
    pub(crate) fn new(device: &wgpu::Device, registry: &mut ShaderRegistry) -> Self {
        let shader = registry.load(device, "rt/resample.wgsl", "Ray Maps Resample Shader");
        let (source, resample) = resample_pipeline(device, shader);
        Self {
            layout: shade_layout(device),
            source,
            resample,
        }
    }

    pub(crate) fn lazy_pipelines(&self) -> &[LazyPipeline; 2] {
        &self.resample
    }

    /// Draws `source` over all of `target`, a layer's first level in `format`.
    pub(super) fn resample(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        (source, sampler): (&wgpu::TextureView, &wgpu::Sampler),
        (target, format): (&wgpu::TextureView, wgpu::TextureFormat),
    ) {
        let group = device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Ray Maps Resample"),
            layout: &self.source,
            entries: &[
                entry(0, wgpu::BindingResource::TextureView(source)),
                entry(1, wgpu::BindingResource::Sampler(sampler)),
            ],
        });
        let mut pass = encoder.counted_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Ray Maps Resample"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let resample = &self.resample[usize::from(format != formats()[0])];
        pass.set_pipeline(resample.get());
        pass.set_bind_group(crate::gpu::ONLY_GROUP, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}
