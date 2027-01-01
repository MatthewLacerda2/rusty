use super::Stamps;
use crate::gpu::ops::{CountedDevice as _, CountedEncoder as _, CountedQueue as _};
use crate::gpu::pipelines::cache::CachedDevice as _;
use crate::Renderer;

/// The load `dev::bench::clock::REFERENCE_MS` was measured on: change it or WORKGROUPS, re-measure.
const SHADER: &str = "
@group(0) @binding(0) var<storage, read_write> sink: array<f32, 64>;

@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>,
        @builtin(local_invocation_index) lane: u32) {
    var x = f32(id.x);
    for (var i = 0u; i < 1024u; i++) {
        x = x * 0.9999 + 1.0;
    }
    sink[lane] = x;
}
";

/// Workgroups per probe: enough to fill every core of a laptop GPU.
const WORKGROUPS: u32 = 256;

pub struct ClockProbe {
    pipeline: wgpu::ComputePipeline,
    bind_group: wgpu::BindGroup,
    stamps: Stamps,
}

impl ClockProbe {
    pub fn new(renderer: &Renderer) -> Option<Self> {
        let (device, queue) = (&renderer.device, &renderer.queue);
        let stamps = Stamps::new(device, queue)?;
        let pipeline = pipeline(device);
        let sink = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Bench clock probe sink"),
            size: 64 * 4,
            usage: wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let bind_group = device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Bench clock probe"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: sink.as_entire_binding(),
            }],
        });
        Some(Self {
            pipeline,
            bind_group,
            stamps,
        })
    }

    pub fn time(&self, renderer: &Renderer) -> Option<f64> {
        let (device, queue) = (&renderer.device, &renderer.queue);
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.counted_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Bench clock probe"),
                timestamp_writes: Some(self.stamps.writes()),
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(crate::gpu::ONLY_GROUP, &self.bind_group, &[]);
            pass.dispatch_workgroups(WORKGROUPS, 1, 1);
        }
        self.stamps.resolve(&mut encoder);
        queue.counted_submit(Some(encoder.finish()));
        self.stamps.read(device)
    }
}

fn pipeline(device: &wgpu::Device) -> wgpu::ComputePipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Bench clock probe"),
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    device.cached_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("Bench clock probe"),
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    })
}

#[cfg(test)]
#[path = "clock_tests.rs"]
mod tests;
