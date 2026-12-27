use std::num::NonZeroU64;

use super::uniform::{DustUniform, Frame};
use super::{Band, Dust};
use crate::draw::batch::DustDraw;
use crate::draw::camera::CameraCtx;
use crate::gpu::bind_layouts::shadow_group_entries;
use crate::gpu::draw_buffers::DrawBuffers;
use crate::gpu::groups;
use crate::gpu::ops::{CountedDevice as _, CountedEncoder as _, CountedQueue as _};
use crate::timing::GpuPass;
use crate::{RenderView, Renderer};
use rusty_components::ParticleEmitterComponent;
use rusty_scene::Scene;

/// A `Dust` per dissolving material slot, at the largest offset alignment a device asks for.
const STRIDE: usize = 256;

/// One emitter's draws, and the group that writes its buffer.
struct Spawn {
    group: wgpu::BindGroup,
    /// The bands by their place in the uniform buffer.
    bands: Vec<Band>,
    id: u32,
}

impl Dust {
    /// Notes a frame of births, and returns its seed.
    fn spawned(&mut self, emitter: &ParticleEmitterComponent, id: u32) -> u32 {
        let lifetime = emitter.lifetime.max.max(emitter.lifetime.min);
        let dies = emitter.runtime.gpu.time() + f64::from(lifetime);
        self.until = Some(self.until.map_or(dies, |until| until.max(dies)));
        self.spawns = self.spawns.wrapping_add(1);
        (emitter.seed as u32 ^ id).wrapping_add(self.spawns.wrapping_mul(0x9e37_79b9))
    }

    fn upload(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        (emitter, bands, frame): (&ParticleEmitterComponent, &[Band], &Frame),
    ) -> wgpu::Buffer {
        let mut bytes = vec![0; bands.len() * STRIDE];
        for (at, band) in bytes.chunks_exact_mut(STRIDE).zip(bands) {
            let uniform = DustUniform::new(emitter, *band, frame);
            at[..std::mem::size_of::<DustUniform>()].copy_from_slice(bytemuck::bytes_of(&uniform));
        }
        let size = bytes.len() as u64;
        let held = self.uniform.take().filter(|b| b.size() >= size);
        let uniform = self.uniform.insert(held.unwrap_or_else(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Dissolve Births Uniform"),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        }));
        queue.counted_write_buffer(uniform, 0, &bytes);
        uniform.clone()
    }
}

impl Renderer {
    /// Every camera calls it; the base one of the main view spawns.
    pub(crate) fn spawn_dust(&mut self, view: &RenderView, ctx: &mut CameraCtx) {
        if !(ctx.is_first && ctx.stack.output.is_some()) {
            return;
        }
        let scene = ctx.scene;
        let ids = self.particle_renderer.gpu.dusting(scene.id());
        if ids.is_empty() {
            return;
        }
        let height = view.scene_size().height;
        let drawn = &ctx.solids.draws.dust;
        let spawns: Vec<Spawn> = (ids.into_iter())
            .filter_map(|id| self.prepare_dust(scene, id, drawn, height))
            .collect();
        if !spawns.is_empty() {
            self.record_dust(ctx.commands.encoder(), view, drawn, &spawns);
        }
    }

    /// Spends the entity's bands; `None` where the camera draws none of them.
    fn prepare_dust(
        &mut self,
        scene: &Scene,
        id: u32,
        drawn: &[DustDraw],
        height: u32,
    ) -> Option<Spawn> {
        let emitter = scene.world.particles(id)?;
        let gpu = &mut self.particle_renderer.gpu;
        let buffers = gpu.emitters.get_mut(&(scene.id(), id))?;
        let pending = buffers.pending(&emitter.runtime.gpu);
        let slots = emitter.particle_cap().min(buffers.capacity);
        let dust = buffers.dust.as_mut()?;
        let shown = |b: &Band| drawn.iter().any(|d| d.of == (id, b.slot));
        let mut bands = std::mem::take(&mut dust.owed);
        bands.retain(shown);
        if bands.is_empty() {
            return None;
        }
        let frame = Frame {
            height,
            slots,
            seed: dust.spawned(&emitter, id),
            pending,
        };
        // The `debris` stage's list goes by it.
        let held = buffers.capacity;
        if std::mem::replace(&mut buffers.emitter.info[1], held) != held {
            let emitter = bytemuck::bytes_of(&buffers.emitter);
            self.queue
                .counted_write_buffer(&buffers.uniform, 0, emitter);
        }
        let uniform = dust.upload((&self.device, &self.queue), (&emitter, &bands, &frame));
        let size = NonZeroU64::new(std::mem::size_of::<DustUniform>() as u64);
        let births = [
            wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &uniform,
                offset: 0,
                size,
            }),
            buffers.particles.as_entire_binding(),
            dust.next.as_entire_binding(),
        ];
        let entry = |(binding, resource)| wgpu::BindGroupEntry { binding, resource };
        let scene_group = shadow_group_entries(
            &self.shadow_uniform_buffer,
            &self.shadow_renderer,
            &self.ssao.no_ao,
            // Black: SSIL's bounce and the surface cache add nothing.
            self.opaque_copy.fallback(),
        );
        let births = (9..).zip(births).map(entry);
        let entries: Vec<_> = scene_group.into_iter().chain(births).collect();
        // Made each frame, as every scene group: a kept one outlives the shadow maps it binds.
        let group = self.device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Dissolve Births Group"),
            layout: &gpu.dust_layout,
            entries: &entries,
        });
        Some(Spawn { group, bands, id })
    }

    fn record_dust(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &RenderView,
        drawn: &[DustDraw],
        spawns: &[Spawn],
    ) {
        let mut pass = encoder.counted_render_pass(&wgpu::RenderPassDescriptor {
            multiview_mask: None,
            label: Some("Dissolve Births"),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &view.depth_view,
                depth_ops: None,
                stencil_ops: None,
            }),
            timestamp_writes: self.gpu_timer.writes(GpuPass::Particles),
            occlusion_query_set: None,
        });
        pass.set_bind_group(groups::GLOBAL, &self.global_bind_group, &[]);
        for DustDraw { draw, pipeline, of } in drawn {
            let Some(spawn) = spawns.iter().find(|s| s.id == of.0) else {
                continue;
            };
            let band = spawn.bands.iter().position(|b| b.slot == of.1);
            let (Some(band), Some(mesh), Some(pipelines)) = (
                band,
                self.gpu_mesh_of(draw.mesh),
                self.surface_shaders.dust(*pipeline),
            ) else {
                continue;
            };
            pass.set_pipeline(pipelines.get(draw.facing));
            pass.set_bind_group(groups::SCENE, &spawn.group, &[(band * STRIDE) as u32]);
            pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
            pass.set_index_buffer(mesh.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
            let offsets = DrawBuffers::offsets(draw.uniform_slot);
            pass.set_bind_group(groups::DRAW, self.draw_buffers.bind_group(), &offsets);
            pass.set_bind_group(groups::MATERIAL, self.materials.group(draw.material), &[]);
            pass.draw_indexed(draw.indices.clone(), 0, draw.instance..draw.instance + 1);
        }
    }
}
