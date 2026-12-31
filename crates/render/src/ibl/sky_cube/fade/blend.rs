use crate::gpu::kept::Kept as KeptBy;
use crate::gpu::ops::{CountedDevice as _, CountedEncoder as _, CountedQueue as _};
use crate::gpu::pipelines::{lazy_compute, LazyCompute};
use crate::gpu::shaders::ShaderRegistry;
use crate::timing::{GpuPass, GpuTimer};
use rusty_scene::MOST_SKIES;

use super::super::gpu::{Cube, GROUP};
use super::super::SKY_FACE;

/// Mirrors `Params` in `engine/shaders/sky/blend.wgsl`: change both together.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Params {
    weights: [f32; MOST_SKIES],
    tints: [[f32; 4]; MOST_SKIES],
}

/// What the cube holds, and a bind group a level.
#[derive(Default)]
pub(super) struct Kept {
    groups: KeptBy<Vec<wgpu::TextureView>, Vec<wgpu::BindGroup>>,
    holds: Option<Params>,
}

/// A cube, its weight and its tint.
pub(super) type Weighed<'a> = (&'a Cube, f32, [f32; 4]);

pub(crate) struct Blend {
    pipeline: LazyCompute,
    params: wgpu::Buffer,
}

impl Blend {
    pub(crate) fn new(device: &wgpu::Device, registry: &mut ShaderRegistry) -> Self {
        let module = registry.load(device, "sky/blend.wgsl", "Sky Fade Blend");
        Self {
            pipeline: lazy_compute(device, &module, ("Sky Fade Blend", "cs_blend"), None),
            params: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Sky Fade Blend"),
                size: std::mem::size_of::<Params>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }

    pub(crate) fn lazy_compute(&self) -> &LazyCompute {
        &self.pipeline
    }

    /// `skies`: at least one.
    pub(super) fn mix(
        &self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        (kept, rebaked): (&mut Kept, bool),
        (skies, out): (&[Weighed], &Cube),
        timer: Option<&GpuTimer>,
    ) {
        // An unused slot reads the last sky at weight 0.
        let at = |i: usize| skies[i.min(skies.len() - 1)];
        let params = Params {
            weights: std::array::from_fn(|i| skies.get(i).map_or(0.0, |s| s.1)),
            tints: std::array::from_fn(|i| at(i).2),
        };
        let mut key: Vec<_> = (0..MOST_SKIES).map(|i| at(i).0.view.clone()).collect();
        key.push(out.view.clone());
        let same = kept.groups.key() == Some(&key) && kept.holds == Some(params);
        if same && !rebaked {
            return;
        }
        kept.holds = Some(params);
        queue.counted_write_buffer(&self.params, 0, bytemuck::bytes_of(&params));
        let layout = self.pipeline.get().get_bind_group_layout(0);
        let groups = kept.groups.get(key, || {
            let levels = 0..out.mips.len();
            levels
                .map(|level| {
                    let skies = (0..MOST_SKIES).map(|i| &at(i).0.mips[level]);
                    let views = skies.chain([&out.mips[level]]);
                    let views = views.map(wgpu::BindingResource::TextureView);
                    let all = [self.params.as_entire_binding()].into_iter().chain(views);
                    let entries: Vec<_> = (0..)
                        .zip(all)
                        .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
                        .collect();
                    device.counted_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("Sky Fade Blend"),
                        layout: &layout,
                        entries: &entries,
                    })
                })
                .collect()
        });
        let label = Some("Sky Fade Blend");
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label });
        {
            let mut pass = encoder.counted_compute_pass(&wgpu::ComputePassDescriptor {
                label,
                timestamp_writes: timer.and_then(|t| t.compute_writes(GpuPass::SkyReflection)),
            });
            pass.set_pipeline(self.pipeline.get());
            for (level, group) in groups.iter().enumerate() {
                pass.set_bind_group(crate::gpu::ONLY_GROUP, group, &[]);
                let n = (SKY_FACE >> level).max(1).div_ceil(GROUP);
                pass.dispatch_workgroups(n, n, 6);
            }
        }
        queue.counted_submit([encoder.finish()]);
    }
}
