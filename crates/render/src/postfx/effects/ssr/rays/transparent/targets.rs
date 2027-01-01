use super::covered::{texels, Rect};
use crate::gpu::bind_entry as entry;
use crate::gpu::ops::CountedDevice as _;
use crate::gpu::DEPTH_FORMAT;
use crate::postfx::HDR_FORMAT;

/// A kind's: its surface, the ray, the ray bounded.
const LAYERS: u32 = 3;

/// Where one kind of ray lives: its size, in the corner of its [`LAYERS`] layers from `first`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Lane {
    size: (u32, u32),
    /// All that is drawn or traced of it.
    rect: Rect,
    first: u32,
}

impl Lane {
    pub(super) fn texels(self) -> u64 {
        let [_, _, w, h] = self.rect;
        u64::from(w) * u64::from(h)
    }

    pub(super) fn within(self, covers: Option<[glam::Vec2; 2]>) -> Self {
        let rect = covers.map_or(self.rect, |covers| texels(covers, self.size));
        Self { rect, ..self }
    }

    pub(super) fn set_viewport(self, pass: &mut wgpu::RenderPass) {
        let (w, h) = self.size;
        pass.set_viewport(0.0, 0.0, w as f32, h as f32, 0.0, 1.0);
        let [x, y, w, h] = self.rect;
        pass.set_scissor_rect(x, y, w, h);
    }
}

/// The texture every kind traced this frame shares, as large as the largest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Shape {
    size: (u32, u32),
    layers: u32,
}

impl Shape {
    /// For the kinds that trace, each at its size.
    pub(super) fn of(sizes: [Option<(u32, u32)>; 2]) -> (Self, [Option<Lane>; 2]) {
        let mut shape = Self {
            size: (1, 1),
            layers: 0,
        };
        let lanes = sizes.map(|size| {
            let size = size?;
            let first = shape.layers;
            shape.layers += LAYERS;
            shape.size = (shape.size.0.max(size.0), shape.size.1.max(size.1));
            let rect = [0, 0, size.0, size.1];
            Some(Lane { size, rect, first })
        });
        (shape, lanes)
    }
}

#[derive(Clone)]
pub(crate) struct TransparentRays {
    pub(super) shape: Shape,
    each: Vec<wgpu::TextureView>,
    groups: Vec<wgpu::BindGroup>,
    pub(crate) layers: wgpu::TextureView,
    pub(super) depth: crate::gpu::memory::TargetView,
    _layers: crate::gpu::memory::TargetTexture,
}

impl TransparentRays {
    pub(super) fn new(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, shape: Shape) -> Self {
        use wgpu::TextureUsages as U;
        let texture = |label, layers, format| {
            device.counted_target(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width: shape.size.0,
                    height: shape.size.1,
                    depth_or_array_layers: layers,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: U::RENDER_ATTACHMENT | U::TEXTURE_BINDING,
                view_formats: &[],
            })
        };
        let all = texture("Transparent Rays", shape.layers, HDR_FORMAT);
        let layer = |base_array_layer| {
            all.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2),
                base_array_layer,
                array_layer_count: Some(1),
                ..Default::default()
            })
        };
        let each: Vec<_> = (0..shape.layers).map(layer).collect();
        let group = |view| {
            device.counted_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Transparent Rays Layer Bind Group"),
                layout,
                entries: &[entry(0, wgpu::BindingResource::TextureView(view))],
            })
        };
        // No pass reads the bounded layer through one.
        let read = each.chunks(LAYERS as usize).flat_map(|kind| &kind[..2]);
        Self {
            shape,
            groups: read.map(group).collect(),
            each,
            layers: all.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            }),
            depth: texture("Transparent Rays Depth", 1, DEPTH_FORMAT).into_view(),
            _layers: all,
        }
    }

    /// The surface, its ray and the ray bounded.
    pub(super) fn of(&self, lane: Lane) -> [&wgpu::TextureView; 3] {
        [0, 1, 2].map(|i| &self.each[(lane.first + i) as usize])
    }

    /// Reading the surface, and its ray.
    pub(super) fn groups(&self, lane: Lane) -> [&wgpu::BindGroup; 2] {
        let first = (lane.first / LAYERS * 2) as usize;
        [&self.groups[first], &self.groups[first + 1]]
    }
}
