use std::num::NonZeroU64;

use super::uniform::{DustUniform, Frame};
use super::Band;
use crate::draw::batch::DustDraw;
use crate::draw::camera::CameraCtx;
use crate::gpu::bind_layouts::shadow_group_entries;
use crate::gpu::draw_buffers::DrawBuffers;
use crate::gpu::groups;
use crate::gpu::ops::{CountedDevice as _, CountedEncoder as _, CountedQueue as _};
use crate::timing::GpuPass;
use crate::{RenderView, Renderer};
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
        let sim = &emitter.runtime.gpu;
        let pending = buffers.pending(sim);
        let slots = emitter.particle_cap().min(buffers.capacity);
        let dust = buffers.dust.as_mut()?;
        let shown = |b: &Band| drawn.iter().any(|d| d.of == (id, b.slot));
        let bands: Vec<Band> = std::mem::take(&mut dust.owed)
            .into_iter()
            .filter(shown)
            .collect();
        if bands.is_empty() {
            return None;
        }
        dust.spawns = dust.spawns.wrapping_add(1);
        let frame = Frame {
            height,
            slots,
            seed: (emitter.seed as u32 ^ id).wrapping_add(dust.spawns.wrapping_mul(0x9e37_79b9)),
            pending,
        };
        let dies = sim.time() + f64::from(emitter.lifetime.max.max(emitter.lifetime.min));
        dust.until = Some(dust.until.map_or(dies, |until| until.max(dies)));
        let mut bytes = vec![0; bands.len() * STRIDE];
        for (at, band) in bytes.chunks_exact_mut(STRIDE).zip(&bands) {
            let uniform = DustUniform::new(&emitter, *band, &frame);
            at[..std::mem::size_of::<DustUniform>()].copy_from_slice(bytemuck::bytes_of(&uniform));
        }
        let size = bytes.len() as u64;
        let held = dust.uniform.take().filter(|b| b.size() >= size);
        let device = &self.device;
        let uniform = held.unwrap_or_else(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Dissolve Births Uniform"),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        self.queue.counted_write_buffer(&uniform, 0, &bytes);
        let mut entries = shadow_group_entries(
            &self.shadow_uniform_buffer,
            &self.shadow_renderer,
            &self.ssao.no_ao,
            self.opaque_copy.fallback(),
        )
        .to_vec();
        let one = NonZeroU64::new(std::mem::size_of::<DustUniform>() as u64);
        let births = [
            wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                buffer: &uniform,
                offset: 0,
                size: one,
            }),
            buffers.particles.as_entire_binding(),
            dust.next.as_entire_binding(),
        ];
        entries.extend(
            (9..)
                .zip(births)
                .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource }),
        );
        // Made each frame, as every scene group: a kept one outlives the shadow maps it binds.
        let group = device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Dissolve Births Group"),
            layout: &gpu.dust_layout,
            entries: &entries,
        });
        dust.uniform = Some(uniform);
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
