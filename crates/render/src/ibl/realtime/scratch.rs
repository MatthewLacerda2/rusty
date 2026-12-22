//! The capture target all realtime probes share, sized to the one it holds faces of.

use crate::gpu::ops::CountedDevice as _;
use block_compression::GpuBlockCompressor;

use super::passes::CapturePasses;
use crate::gpu::textures::compressed::gpu_bytes;
use crate::ibl::reflection_prefilter::gpu::{rough_texture, ProbePrefilter, RoughPass};
use crate::ibl::reflection_prefilter::mip_count;
use crate::{RenderView, OFFSCREEN_FORMAT};

pub(super) struct Scratch {
    /// Texels.
    pub size: u32,
    pub owner: Option<u64>,
    pub done: [bool; 6],
    pub view: RenderView,
    pub face_target: wgpu::Texture,
    pub output: wgpu::TextureView,
    /// The prefilter's source, and mip 0 of the probe's cube.
    pub cube: wgpu::Texture,
    pub rough: wgpu::Texture,
    pub halves: Vec<(u32, wgpu::BindGroup)>,
    pub rough_pass: RoughPass,
    pub passes: CapturePasses,
    pub bc6h: Option<Bc6h>,
}

pub(super) struct Bc6h {
    pub compressor: GpuBlockCompressor,
    /// Mips under 4×4, clamped out to one block.
    pub pad: wgpu::Texture,
    pub blocks: wgpu::Buffer,
}

impl Scratch {
    pub(super) fn new(
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        prefilter: &ProbePrefilter,
        size: u32,
    ) -> Self {
        let face_target = crate::Renderer::face_target(device, size);
        let output = face_target.create_view(&Default::default());
        let view = RenderView::targetless(device, OFFSCREEN_FORMAT, size, size);
        let levels = mip_count(size);
        let cube = cube_texture(device, size, levels);
        let sizes: Vec<u32> = (1..levels).map(|level| (size >> level).max(1)).collect();
        let rough = rough_texture(device, &sizes);
        let passes = CapturePasses::new(device);
        let halves = (1..levels)
            .map(|level| {
                let views = (mip_view(&cube, level - 1), mip_view(&cube, level));
                let group = passes.halve_group(device, (&views.0, &views.1));
                ((size >> level).max(1), group)
            })
            .collect();
        let rough_pass = prefilter.rough_pass((device, queue), (&cube, size), &rough);
        Self {
            size,
            owner: None,
            done: [false; 6],
            view,
            face_target,
            output,
            cube,
            rough,
            halves,
            rough_pass,
            passes,
            bc6h: None,
        }
    }

    /// Bytes, leaving out the view's post-effect targets, which a capture never runs.
    pub(super) fn gpu_bytes(&self) -> u64 {
        let view = [
            &self.view.post_fx.scene_hdr.texture,
            &self.view.depth_texture,
        ];
        let own = [&self.face_target, &self.cube, &self.rough];
        let bc6h = (self.bc6h.as_ref()).map_or(0, |b| gpu_bytes(&b.pad) + b.blocks.size());
        view.iter().chain(&own).map(|t| gpu_bytes(t)).sum::<u64>() + bc6h
    }
}

fn cube_texture(device: &wgpu::Device, size: u32, levels: u32) -> wgpu::Texture {
    device.counted_texture(&wgpu::TextureDescriptor {
        label: Some("Realtime Probe Capture Cube"),
        size: wgpu::Extent3d {
            width: size,
            height: size,
            depth_or_array_layers: 6,
        },
        mip_level_count: levels,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba16Float,
        usage: wgpu::TextureUsages::STORAGE_BINDING
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

pub(super) fn mip_view(texture: &wgpu::Texture, level: u32) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        base_mip_level: level,
        mip_level_count: Some(1),
        ..Default::default()
    })
}

pub(super) fn face_view(texture: &wgpu::Texture, level: u32, layer: u32) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2),
        base_mip_level: level,
        mip_level_count: Some(1),
        base_array_layer: layer,
        array_layer_count: Some(1),
        ..Default::default()
    })
}
