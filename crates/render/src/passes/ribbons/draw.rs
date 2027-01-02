use crate::gpu::ops::{CountedEncoder as _, CountedQueue as _};
use crate::postfx::effects::taa;
use std::rc::Rc;

use glam::Mat4;

use super::collect::Ribbons;
use super::RibbonGlobals;
use crate::gpu::uniforms::FogUniform;
use crate::passes::particles::ParticleDraws;
use crate::timing::GpuPass;
use crate::{GpuTexture, RenderView, Renderer};
use rusty_scene::{Camera, Scene};

/// `ribbons.wgsl`'s `@group`s: change the two together.
const GLOBALS: u32 = 0;
const TEXTURE: u32 = 1;

impl Renderer {
    /// Every ribbon before every sprite particle. `view_proj` is the solids' (jittered under TAA),
    /// so a depth-tested or depth-faded effect lines up with the depth it reads. A bake capture
    /// draws neither: an effect is never static, and its live state would bake into the probe.
    pub(crate) fn draw_effects(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        view: &mut RenderView,
        scene: &Scene,
        (camera, stack_index): (&Camera, f32),
        view_proj: Mat4,
    ) -> ParticleDraws {
        if self.capture.static_only {
            return ParticleDraws::default();
        }
        let ribbons = self.draw_ribbons(encoder, view, scene, (camera, stack_index), view_proj);
        let mut draws = self.draw_particles(encoder, view, scene, camera, view_proj);
        draws.draw_calls += ribbons;
        draws
    }

    pub(crate) fn draw_ribbons(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        view: &RenderView,
        scene: &Scene,
        (camera, stack_index): (&Camera, f32),
        view_proj: Mat4,
    ) -> u32 {
        // Taken out for the frame, so the renderer can be borrowed while they are read.
        let mut ribbons = std::mem::take(&mut self.ribbon_renderer.lists);
        ribbons.collect(scene, camera);
        let pass = (camera, stack_index, view_proj);
        let draws = self.upload_ribbons(encoder, (view, scene), &ribbons, pass);
        self.ribbon_renderer.lists = ribbons;
        draws
    }

    fn upload_ribbons(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        (view, scene): (&RenderView, &Scene),
        ribbons: &Ribbons,
        (camera, stack_index, view_proj): (&Camera, f32, Mat4),
    ) -> u32 {
        if ribbons.draws.is_empty() {
            return 0;
        }
        let globals = RibbonGlobals {
            view_proj: view_proj.to_cols_array(),
            cam_pos: camera.position.extend(stack_index).to_array(),
            fog: FogUniform::from_settings(&scene.fog),
        };
        let rr = &mut self.ribbon_renderer;
        rr.vertices.upload(
            &self.device,
            &self.queue,
            bytemuck::cast_slice(&ribbons.vertices),
        );
        rr.indices.upload(
            &self.device,
            &self.queue,
            bytemuck::cast_slice(&ribbons.indices),
        );
        self.queue
            .counted_write_buffer(&rr.globals_buffer, 0, bytemuck::bytes_of(&globals));
        // Due renders only, as `draw_particles` notes its maps.
        if self.notes_due() {
            for texture in ribbons.draws.iter().filter_map(|(d, _)| d.texture.as_ref()) {
                self.note_map(scene.id(), texture.as_str());
            }
        }
        let textures: Vec<Option<Rc<GpuTexture>>> = ribbons
            .draws
            .iter()
            .map(|(d, _)| d.texture.as_ref().map(|p| self.load_texture(p)))
            .collect();
        self.encode_ribbon_pass(encoder, view, ribbons, &textures);
        ribbons.draws.len() as u32
    }

    fn encode_ribbon_pass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        view: &RenderView,
        ribbons: &Ribbons,
        textures: &[Option<Rc<GpuTexture>>],
    ) {
        let rr = &self.ribbon_renderer;
        {
            let reactive = taa::reactive_view(&view.post_fx).is_some();
            let counting = crate::passes::overdraw::counts(view).is_some();
            let mut pass = effect_pass(encoder, view, self.gpu_timer.writes(GpuPass::Ribbons));
            pass.set_bind_group(GLOBALS, &rr.globals_bind_group, &[]);
            pass.set_vertex_buffer(0, rr.vertices.buffer().slice(..));
            pass.set_index_buffer(rr.indices.buffer().slice(..), wgpu::IndexFormat::Uint32);
            for ((draw, _), texture) in ribbons.draws.iter().zip(textures) {
                let tex = texture.as_deref().unwrap_or(&rr.white);
                pass.set_pipeline(match counting {
                    true => rr.counting_pipeline(),
                    false => rr.pipeline_for(draw.blend, reactive),
                });
                pass.set_bind_group(TEXTURE, &tex.bind_group, &[]);
                pass.draw_indexed(draw.first..draw.first + draw.count, 0, 0..1);
            }
        }
    }
}

fn effect_pass<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    view: &'e RenderView,
    timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
) -> wgpu::RenderPass<'e> {
    encoder.counted_render_pass(&wgpu::RenderPassDescriptor {
        multiview_mask: None,
        label: Some("Ribbon Pass"),
        color_attachments: &crate::passes::overdraw::attachments(view),
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &view.depth_view,
            depth_ops: Some(wgpu::Operations {
                load: wgpu::LoadOp::Load,
                store: wgpu::StoreOp::Store,
            }),
            stencil_ops: None,
        }),
        timestamp_writes,
        occlusion_query_set: None,
    })
}
