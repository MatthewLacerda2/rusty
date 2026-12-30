//! The base camera's opaque depth (no glass, overlays or particles), kept for the next
//! frame's step. A step takes it, so it is never older than the view's last frame.

use glam::{Mat4, Vec3};

use crate::draw::camera::CameraCtx;
use crate::gpu::layout_entries::{depth_entry, uniform_entry};
use crate::gpu::ops::{CountedDevice as _, CountedEncoder as _, CountedQueue as _};
use crate::gpu::DEPTH_FORMAT;
use crate::motion::{shifted_view, HistoryKey};
use crate::{PixelSize, RenderView, Renderer};
use rusty_components::particle::CollisionSource;
use rusty_components::{CollisionResponse, ParticleEmitterComponent};
use rusty_scene::Scene;

/// `lighting::screen_space::View`.
#[repr(C)]
#[derive(Copy, Clone, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct SeenUniform {
    inv_view_proj: [f32; 16],
    view_proj: [f32; 16],
    eye: [f32; 4],
    forward: [f32; 4],
}

#[derive(Clone, Copy)]
struct Seen {
    view_proj: Mat4,
    eye: Vec3,
    forward: Vec3,
    key: HistoryKey,
    /// A resize drops the depth; a change of render scale does not.
    output: PixelSize,
}

struct Target {
    texture: crate::gpu::memory::TargetTexture,
    uniform: wgpu::Buffer,
    group: wgpu::BindGroup,
}

#[derive(Default)]
pub(crate) struct KeptDepth {
    target: Option<Target>,
    seen: Option<Seen>,
}

impl KeptDepth {
    pub(crate) fn texture(&self) -> Option<&wgpu::Texture> {
        self.target.as_ref().map(|t| &*t.texture)
    }
}

pub(crate) fn layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let compute = wgpu::ShaderStages::COMPUTE;
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("GPU Particle Depth Layout"),
        entries: &[
            uniform_entry(0, compute),
            wgpu::BindGroupLayoutEntry {
                visibility: compute,
                ..depth_entry(1, wgpu::TextureViewDimension::D2)
            },
        ],
    })
}

fn target(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, size: wgpu::Extent3d) -> Target {
    let texture = device.counted_target(&wgpu::TextureDescriptor {
        label: Some("GPU Particle Depth"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let uniform = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("GPU Particle Depth Camera"),
        size: std::mem::size_of::<SeenUniform>() as u64,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let group = device.counted_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("GPU Particle Depth Group"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(&view),
            },
        ],
    });
    Target {
        texture,
        uniform,
        group,
    }
}

/// With no depth: zero matrices put nothing on screen.
pub(crate) fn none(device: &wgpu::Device, layout: &wgpu::BindGroupLayout) -> wgpu::BindGroup {
    let size = wgpu::Extent3d {
        width: 1,
        height: 1,
        depth_or_array_layers: 1,
    };
    target(device, layout, size).group
}

/// An emitter whose particles meet something on the GPU.
pub(super) fn responds(e: &ParticleEmitterComponent) -> bool {
    e.on_gpu() && e.runtime.initialized && e.collision != CollisionResponse::None
}

pub(crate) fn collides(scene: &Scene) -> bool {
    any_colliding(scene, |_| true)
}

fn any_colliding(scene: &Scene, also: impl Fn(&ParticleEmitterComponent) -> bool) -> bool {
    scene.world.ids_with_particles().into_iter().any(|id| {
        let emitter = scene.world.particles(id);
        emitter.is_some_and(|e| responds(&e) && also(&e))
    })
}

impl Renderer {
    /// Last frame's depth, unless the view was resized or cut since; while an emitter
    /// collides with it, asks for this frame's too. `traced`: the ray tree is to be had, so
    /// a `Static` emitter reads no depth.
    pub(crate) fn take_particle_depth(
        &mut self,
        view: &mut RenderView,
        scene: &Scene,
        (base, traced): (Option<u32>, bool),
    ) -> Option<wgpu::BindGroup> {
        let wanted = any_colliding(scene, |e| {
            !traced || e.collision_source == CollisionSource::Depth
        });
        if !wanted {
            view.particle_depth = None;
            return None;
        }
        let size = view.size();
        let kept = view.particle_depth.get_or_insert_with(Default::default);
        let seen = kept.seen.take()?;
        let key = HistoryKey::new(scene, base);
        if !key.continues(&seen.key) || seen.output != size {
            return None;
        }
        let target = kept.target.as_ref()?;
        let by = key.moved_since(&seen.key);
        let view_proj = shifted_view(seen.view_proj, by);
        let uniform = SeenUniform {
            inv_view_proj: view_proj.inverse().to_cols_array(),
            view_proj: view_proj.to_cols_array(),
            eye: (seen.eye + by).extend(0.0).to_array(),
            forward: seen.forward.extend(0.0).to_array(),
        };
        self.queue
            .counted_write_buffer(&target.uniform, 0, bytemuck::bytes_of(&uniform));
        Some(target.group.clone())
    }

    pub(crate) fn keep_particle_depth(&self, view: &mut RenderView, ctx: &mut CameraCtx) {
        let output = view.size();
        let size = view.depth_texture.size();
        let Some(kept) = view.particle_depth.as_mut() else {
            return;
        };
        if kept
            .target
            .as_ref()
            .is_none_or(|t| t.texture.size() != size)
        {
            let layout = &self.particle_renderer.gpu.depth_layout;
            kept.target = Some(target(&self.device, layout, size));
        }
        let Some(target) = &kept.target else {
            return;
        };
        ctx.commands.encoder().counted_copy_texture_to_texture(
            view.depth_texture.as_image_copy(),
            target.texture.as_image_copy(),
            size,
        );
        kept.seen = Some(Seen {
            view_proj: ctx.view_proj,
            eye: ctx.cam.position,
            forward: ctx.cam.forward(),
            key: HistoryKey::new(ctx.scene, ctx.stack.base_id),
            output,
        });
    }
}
