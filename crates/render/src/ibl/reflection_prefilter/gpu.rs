use crate::gpu::ops::{CountedDevice as _, CountedEncoder as _, CountedQueue as _, Writes};
use crate::gpu::pipelines::cache::CachedDevice as _;
use glam::Vec3;

use super::source::{encode_face, source_chain};
use super::{mip_count, PrefilteredCubemap, SAMPLE_COUNT, TEXEL_BYTES};
use crate::gpu::shaders::ShaderRegistry;
use crate::ibl::cube_sample::FaceProjections;
use crate::CubemapCapture;

/// Invocations per workgroup edge: `@workgroup_size(8, 8, 1)` in `ibl/probe_prefilter.wgsl`.
const GROUP: u32 = 8;

pub(crate) struct ProbePrefilter {
    pipeline: wgpu::ComputePipeline,
}

/// One dispatch's bind group per rough mip, with that mip's face size.
pub(crate) struct RoughPass {
    groups: Vec<(u32, wgpu::BindGroup)>,
}

impl ProbePrefilter {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let mut registry = ShaderRegistry::new(rusty_shadergen::engine_shader_dir());
        let label = "Reflection Probe Prefilter";
        let module = registry.load(device, "ibl/probe_prefilter.wgsl", label);
        let pipeline = device.cached_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some(label),
            layout: None,
            module: &module,
            entry_point: Some("cs_prefilter"),
            compilation_options: Default::default(),
            cache: None,
        });
        Self { pipeline }
    }

    pub(crate) fn run(
        &self,
        (device, writes): (&wgpu::Device, Writes),
        capture: &CubemapCapture,
    ) -> PrefilteredCubemap {
        let base = capture.resolution.max(1);
        let levels = mip_count(base);
        let chain = source_chain(capture);
        let mut mips = vec![chain[0].each_ref().map(|face| encode_face(face))];
        if levels > 1 {
            let sizes: Vec<u32> = (1..levels).map(|level| (base >> level).max(1)).collect();
            let rough = self.filter((device, writes), (&chain, base), &sizes);
            let texel = TEXEL_BYTES as u32;
            let read = crate::readback::read_cube_mips(device, writes.0, (&rough, texel), &sizes);
            mips.extend(read);
        }
        PrefilteredCubemap {
            mips,
            base_size: base,
        }
    }

    fn filter(
        &self,
        (device, writes): (&wgpu::Device, Writes),
        (chain, base): (&[[Vec<Vec3>; 6]], u32),
        sizes: &[u32],
    ) -> wgpu::Texture {
        let queue = writes.0;
        let source = upload(device, writes, chain, base);
        let rough = rough_texture(device, sizes);
        let pass = self.rough_pass((device, queue), (&source, base), &rough);
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("Reflection Probe Prefilter"),
        });
        self.record(&mut encoder, &pass);
        queue.counted_submit(std::iter::once(encoder.finish()));
        rough
    }

    /// The bind groups that filter `source`'s chain (every mip, six layers) into `rough`'s mips,
    /// one per rough mip: built once, so a realtime probe records them update after update.
    pub(crate) fn rough_pass(
        &self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        (source, base): (&wgpu::Texture, u32),
        rough: &wgpu::Texture,
    ) -> RoughPass {
        let source = source.create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        let projections = FaceProjections::new();
        let last = rough.mip_level_count();
        let groups = (1..=last)
            .map(|level| {
                let size = (base >> level).max(1);
                let roughness = level as f32 / last as f32;
                let params = params([roughness, size as f32, base as f32], &projections);
                let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("Reflection Probe Prefilter Params"),
                    size: (params.len() * 4) as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                queue.counted_write_buffer(&buffer, 0, bytemuck::cast_slice(&params));
                let out = rough.create_view(&wgpu::TextureViewDescriptor {
                    dimension: Some(wgpu::TextureViewDimension::D2Array),
                    base_mip_level: level - 1,
                    mip_level_count: Some(1),
                    ..Default::default()
                });
                (size, self.group(device, &buffer, &source, &out))
            })
            .collect();
        RoughPass { groups }
    }

    pub(crate) fn record(&self, encoder: &mut wgpu::CommandEncoder, rough: &RoughPass) {
        self.record_mips(encoder, (rough, 0..rough.groups.len()), None);
    }

    /// `mips` of the rough chain, from 0 for the first below the mirror level.
    pub(crate) fn record_mips(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        (rough, mips): (&RoughPass, std::ops::Range<usize>),
        timestamp_writes: Option<wgpu::ComputePassTimestampWrites<'_>>,
    ) {
        let mut pass = encoder.counted_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("Reflection Probe Prefilter"),
            timestamp_writes,
        });
        pass.set_pipeline(&self.pipeline);
        for (size, group) in &rough.groups[mips] {
            pass.set_bind_group(crate::gpu::ONLY_GROUP, group, &[]);
            let n = size.div_ceil(GROUP);
            pass.dispatch_workgroups(n, n, 6);
        }
    }

    fn group(
        &self,
        device: &wgpu::Device,
        params: &wgpu::Buffer,
        source: &wgpu::TextureView,
        out: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        use wgpu::BindingResource::TextureView;
        let resources = [
            params.as_entire_binding(),
            TextureView(source),
            TextureView(out),
        ];
        let entries: Vec<_> = (0..)
            .zip(resources)
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
            .collect();
        device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Reflection Probe Prefilter"),
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &entries,
        })
    }
}

/// Mirrors `Params` in `ibl/probe_prefilter.wgsl`: `p` is roughness, mip size, capture size.
fn params(p: [f32; 3], projections: &FaceProjections) -> Vec<f32> {
    let (view_proj, inverse) = projections.matrices();
    let mut out = vec![p[0], p[1], p[2], SAMPLE_COUNT as f32];
    for m in view_proj.iter().chain(inverse) {
        out.extend_from_slice(&m.to_cols_array());
    }
    out
}

fn upload(
    device: &wgpu::Device,
    (queue, staging): Writes,
    chain: &[[Vec<Vec3>; 6]],
    base: u32,
) -> wgpu::Texture {
    let size = wgpu::Extent3d {
        width: base,
        height: base,
        depth_or_array_layers: 6,
    };
    let texture = device.counted_texture(&wgpu::TextureDescriptor {
        label: Some("Reflection Probe Capture"),
        size,
        mip_level_count: chain.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    for (mip_level, faces) in (0..).zip(chain) {
        let edge = (base >> mip_level).max(1);
        for (layer, face) in (0..).zip(faces) {
            queue.counted_write_texture(
                staging,
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: layer,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                &encode_face(face),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(edge * TEXEL_BYTES as u32),
                    rows_per_image: Some(edge),
                },
                wgpu::Extent3d {
                    width: edge,
                    height: edge,
                    depth_or_array_layers: 1,
                },
            );
        }
    }
    texture
}

/// `Rgba16Float` is a storage format WebGPU guarantees, so every adapter takes the compute write.
/// Sampled too, so a realtime probe's BC6H encoder reads it (`ibl::realtime::write`).
pub(crate) fn rough_texture(device: &wgpu::Device, sizes: &[u32]) -> wgpu::Texture {
    device.counted_texture(&wgpu::TextureDescriptor {
        label: Some("Reflection Probe Rough Mips"),
        size: wgpu::Extent3d {
            width: sizes[0],
            height: sizes[0],
            depth_or_array_layers: 6,
        },
        mip_level_count: sizes.len() as u32,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::STORAGE_BINDING
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

#[cfg(test)]
#[path = "gpu_tests.rs"]
mod tests;
