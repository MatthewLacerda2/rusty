use super::{SsaoFrame, SsaoTargets, Stage};
use crate::draw::pass::ScenePassFrame;
use crate::draw::record::Solids;
use crate::gpu::bind_layouts::create_shadow_bind_group;
use crate::gpu::groups;
use crate::gpu::ops::{CountedEncoder as _, CountedQueue as _};
use crate::gpu::pipelines::surface::SolidPass;
use crate::passes::hiz::Culled;
use crate::passes::transparent::OpaqueViews;
use crate::postfx::effects::ssil::SsilTargets;
use crate::postfx::effects::surface_cache::SurfaceCache;
use crate::timing::GpuPass;
use crate::{RenderView, Renderer};

pub(crate) type DepthPass<'a> = (
    &'a str,
    Option<wgpu::RenderPassTimestampWrites<'a>>,
    wgpu::LoadOp<f32>,
);

impl Renderer {
    pub(crate) fn record_ssao(
        &mut self,
        view: &mut RenderView,
        encoder: &mut wgpu::CommandEncoder,
        frame: &SsaoFrame,
    ) {
        let size = view.scene_size();
        let divisor = frame.plan.quality.resolution_divisor;
        if !view
            .ssao
            .as_ref()
            .is_some_and(|t| t.matches(size.width, size.height, divisor))
        {
            let full = (size.width, size.height);
            view.ssao = Some(SsaoTargets::new(self, &view.depth_view, full, divisor));
        }
        let targets = view.ssao.as_ref().expect("allocated above");
        self.queue
            .counted_write_buffer(&targets.uniform, 0, bytemuck::bytes_of(&frame.uniform()));
        let (ssao, timer) = (&self.ssao, &self.gpu_timer);
        let ao = (&targets.ao_group, &targets.raw);
        ssao.fullscreen(encoder, Stage::Occlusion, ao, timer);
        let blur = (&targets.blur_group, targets.blur_target());
        ssao.fullscreen(encoder, Stage::Blur, blur, timer);
        if let Some(group) = &targets.upsample_group {
            ssao.fullscreen(encoder, Stage::Upsample, (group, &targets.ao), timer);
        }

        let (w, h) = targets.raw_size;
        let c = &mut self.frame_counters;
        c.ssao_samples += u64::from(w) * u64::from(h) * u64::from(frame.plan.quality.samples);
    }

    /// The depth prepass and what reads its depth, then the scene group the opaque pass binds.
    pub(crate) fn record_screen_space(
        &mut self,
        view: &mut RenderView,
        encoder: &mut wgpu::CommandEncoder,
        frame: &ScenePassFrame,
        solids: Solids,
    ) -> wgpu::BindGroup {
        if frame.screen_space || self.primes(view, frame) {
            let stand_ins = frame.stand_ins_laid();
            self.record_prepass(encoder, &view.depth_view, (solids, stand_ins));
            self.count_prepass(solids, stand_ins);
        }
        if let Some(ssao) = &frame.ssao {
            self.record_ssao(view, encoder, ssao);
        }
        if let Some(eye) = &frame.surface_cache {
            self.record_surface_cache(view, encoder, eye);
        }
        // It fits its reach to the light the cache just left.
        if let Some(ssil) = &frame.ssil {
            self.record_ssil(view, encoder, ssil);
        }
        self.scene_group(view, frame)
    }

    pub(crate) fn count_prepass(&mut self, solids: Solids, stand_ins: &[(usize, u8)]) {
        let prepass = solids.0.iter().filter(|b| b.key.in_prepass());
        let draws = prepass.map(|b| (b.key.indices.len(), b.instances.len() as u32));
        let read = solids.1.map(|culled| culled.triangles.map(|t| t.late));
        self.frame_counters.add_read_draws(draws, read.flatten());
        let draws = self.stand_ins.draws_of(stand_ins);
        self.frame_counters.add_draws(draws);
    }

    /// SSIL's bounce takes the opaque copy's slot and the surface cache's light the translucents'
    /// rays': the opaque pass reads neither, and has no texture slot free.
    /// Made each frame, not kept on the view: a kept one outlives the shadow maps it binds.
    fn scene_group(&self, view: &RenderView, frame: &ScenePassFrame) -> wgpu::BindGroup {
        let targets = &view.post_fx.targets;
        let ssao = view.ssao.as_ref().filter(|_| frame.ssao.is_some());
        let ssil = targets
            .get::<SsilTargets>()
            .filter(|_| frame.ssil.is_some());
        let cache = targets.get::<SurfaceCache>();
        let cache = cache.filter(|_| frame.surface_cache.is_some());
        let cache = cache.and_then(SurfaceCache::read);
        if ssao.is_none() && ssil.is_none() && cache.is_none() {
            return self.shadow_bind_group.clone();
        }
        let none = self.opaque_copy.fallback();
        create_shadow_bind_group(
            &self.device,
            &self.shadow_layout,
            &self.shadow_uniform_buffer,
            &self.shadow_renderer,
            ssao.map_or(&self.ssao.no_ao, SsaoTargets::ao),
            OpaqueViews {
                texture: ssil.map_or(none.texture, SsilTargets::result),
                rays: cache.unwrap_or(none.rays),
                ..none
            },
        )
    }

    pub(crate) fn record_prepass(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        depth: &wgpu::TextureView,
        (solids, stand_ins): (Solids, &[(usize, u8)]),
    ) {
        let timed = self.gpu_timer.writes(GpuPass::DepthPrepass);
        let late = solids.1.and_then(Culled::late);
        let (solids, load) = match &late {
            Some(late) => ((solids.0, Some(late)), wgpu::LoadOp::Load),
            None => (solids, crate::gpu::depth::CLEAR),
        };
        let pass = ("Depth Prepass", timed, load);
        let mut pass = self.record_depth(encoder, depth, solids, pass);
        self.stand_ins.draw_depth(&mut pass, stand_ins);
    }

    /// The pass it leaves open, for what else belongs in that depth.
    pub(crate) fn record_depth<'a>(
        &'a self,
        encoder: &'a mut wgpu::CommandEncoder,
        depth: &wgpu::TextureView,
        solids: Solids<'a>,
        (label, timestamp_writes, load): DepthPass,
    ) -> wgpu::RenderPass<'a> {
        let mut pass = encoder.counted_render_pass(&wgpu::RenderPassDescriptor {
            multiview_mask: None,
            label: Some(label),
            color_attachments: &[],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                depth_ops: Some(wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes,
            occlusion_query_set: None,
        });
        pass.set_bind_group(groups::GLOBAL, &self.global_bind_group, &[]);
        // The prepass reads nothing from the scene group; the no-AO one satisfies the layout.
        pass.set_bind_group(groups::SCENE, &self.shadow_bind_group, &[]);
        self.draw_solids(
            &mut pass,
            solids,
            SolidPass::Prepass(&self.prepass_pipeline),
        );
        pass
    }
}
