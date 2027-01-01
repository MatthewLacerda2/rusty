use rusty_gpu::ops::CountedDevice as _;
use std::collections::HashMap;

use crate::{UiGpu, UiRenderer, UiViewCache};
use rusty_gpu::grow_buffer::GrowBuffer;
use rusty_shadergen::params::PackedParams;

/// One graphic's slot; mirrors `UiShade` in `rusty_shadergen::params::UI_UNIFORM_DECL`: change both
/// together.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct UiShadeUniform {
    origin_x: [f32; 4],
    axis_y_size: [f32; 4],
    time: [f32; 4],
    v: PackedParams,
}

pub(crate) struct ShadeUniforms {
    buffer: GrowBuffer,
    pub(super) group: wgpu::BindGroup,
    pub(super) offsets: Offsets,
}

type Offsets = HashMap<(usize, usize), u32>;

pub(super) const SLOT: u64 = std::mem::size_of::<UiShadeUniform>() as u64;

impl UiRenderer {
    pub(crate) fn prepare_shades(&mut self, gpu: UiGpu, cache: &mut UiViewCache, time: f32) {
        let (bytes, offsets) = self.pack_shades(gpu.device, cache, time);
        if offsets.is_empty() {
            if let Some(u) = &mut cache.shades {
                u.offsets.clear();
            }
            return;
        }
        self.upload_shades(gpu, cache, &bytes, offsets);
    }

    fn pack_shades(
        &mut self,
        device: &wgpu::Device,
        cache: &UiViewCache,
        time: f32,
    ) -> (Vec<u8>, Offsets) {
        let shaders = &mut self.shaders;
        shaders.refresh();
        let align = device.limits().min_uniform_buffer_offset_alignment as usize;
        let stride = (SLOT as usize).next_multiple_of(align);
        let (mut bytes, mut offsets) = (Vec::new(), HashMap::new());
        for (c, canvas) in cache.canvases().iter().enumerate() {
            for (b, batch) in canvas.mesh.batches.iter().enumerate() {
                let Some(shade) = &batch.shade else { continue };
                let Some(variant) = shaders.variant(device, &shade.shader.name) else {
                    continue;
                };
                let [o, x, y] = shade.rect;
                let u = UiShadeUniform {
                    origin_x: [o[0], o[1], x[0], x[1]],
                    axis_y_size: [y[0], y[1], shade.size.x, shade.size.y],
                    time: [time, 0.0, 0.0, 0.0],
                    v: variant.params.pack(&shade.shader.params),
                };
                offsets.insert((c, b), bytes.len() as u32);
                bytes.extend_from_slice(bytemuck::bytes_of(&u));
                bytes.resize(bytes.len() + stride - SLOT as usize, 0);
            }
        }
        (bytes, offsets)
    }

    fn upload_shades(&self, gpu: UiGpu, cache: &mut UiViewCache, bytes: &[u8], offsets: Offsets) {
        let layout = &self.shaders.shade_layout;
        let bind = |buffer: &wgpu::Buffer| {
            gpu.device.counted_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("UI Shade Uniforms"),
                layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer,
                        offset: 0,
                        size: wgpu::BufferSize::new(SLOT),
                    }),
                }],
            })
        };
        match &mut cache.shades {
            Some(u) => {
                if u.buffer.upload(gpu.device, gpu.writes.0, bytes) {
                    u.group = bind(u.buffer.buffer());
                }
                u.offsets = offsets;
            }
            None => {
                let usage = wgpu::BufferUsages::UNIFORM;
                let mut buffer = GrowBuffer::new(gpu.device, "UI Shade Uniforms", usage);
                buffer.upload(gpu.device, gpu.writes.0, bytes);
                let group = bind(buffer.buffer());
                cache.shades = Some(ShadeUniforms {
                    buffer,
                    group,
                    offsets,
                });
            }
        }
    }
}
