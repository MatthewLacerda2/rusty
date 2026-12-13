//! The capture's compute passes, `engine/shaders/ibl/probe_capture.wgsl`.

use crate::gpu::ops::{CountedDevice as _, CountedEncoder as _};
use crate::gpu::shaders::ShaderRegistry;

/// `cs_mirror`'s and `cs_halve`'s workgroup edge.
const GROUP: u32 = 8;

pub(super) struct CapturePasses {
    mirror: wgpu::ComputePipeline,
    halve: wgpu::ComputePipeline,
    pad: wgpu::ComputePipeline,
}

impl CapturePasses {
    pub(super) fn new(device: &wgpu::Device) -> Self {
        let mut registry = ShaderRegistry::new(rusty_shadergen::engine_shader_dir());
        let label = "Realtime Probe Capture";
        let module = registry.load(device, "ibl/probe_capture.wgsl", label);
        let pipeline = |entry: &str| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(label),
                layout: None,
                module: &module,
                entry_point: Some(entry),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        Self {
            mirror: pipeline("cs_mirror"),
            halve: pipeline("cs_halve"),
            pad: pipeline("cs_pad"),
        }
    }

    pub(super) fn mirror(
        &self,
        (device, encoder): (&wgpu::Device, &mut wgpu::CommandEncoder),
        (face, out): (&wgpu::TextureView, &wgpu::TextureView),
        size: u32,
    ) {
        let group = bind(device, &self.mirror, &[(0, face), (1, out)]);
        let n = size.div_ceil(GROUP);
        run(encoder, &self.mirror, &group, [n, n, 1]);
    }

    pub(super) fn halve_group(
        &self,
        device: &wgpu::Device,
        (above, below): (&wgpu::TextureView, &wgpu::TextureView),
    ) -> wgpu::BindGroup {
        bind(device, &self.halve, &[(2, above), (3, below)])
    }

    pub(super) fn halve(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        groups: &[(u32, wgpu::BindGroup)],
    ) {
        for (size, group) in groups {
            let n = size.div_ceil(GROUP);
            run(encoder, &self.halve, group, [n, n, 6]);
        }
    }

    pub(super) fn pad(
        &self,
        (device, encoder): (&wgpu::Device, &mut wgpu::CommandEncoder),
        (small, block): (&wgpu::TextureView, &wgpu::TextureView),
    ) {
        let group = bind(device, &self.pad, &[(4, small), (5, block)]);
        run(encoder, &self.pad, &group, [1, 1, 6]);
    }
}

fn bind(
    device: &wgpu::Device,
    pipeline: &wgpu::ComputePipeline,
    views: &[(u32, &wgpu::TextureView)],
) -> wgpu::BindGroup {
    let entries: Vec<_> = (views.iter())
        .map(|&(binding, view)| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        })
        .collect();
    device.counted_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Realtime Probe Capture"),
        layout: &pipeline.get_bind_group_layout(crate::gpu::ONLY_GROUP),
        entries: &entries,
    })
}

fn run(
    encoder: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::ComputePipeline,
    group: &wgpu::BindGroup,
    [x, y, z]: [u32; 3],
) {
    let mut pass = encoder.counted_compute_pass(&wgpu::ComputePassDescriptor {
        label: Some("Realtime Probe Capture"),
        timestamp_writes: None,
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(crate::gpu::ONLY_GROUP, group, &[]);
    pass.dispatch_workgroups(x, y, z);
}
