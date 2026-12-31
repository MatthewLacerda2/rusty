use crate::draw::batch::OpaqueBatches;
use crate::gpu::global_group::GlobalGroup;
use crate::gpu::groups;
use crate::gpu::ops::CountedEncoder as _;
use crate::gpu::pipelines::surface::{Flipped, SolidPass};
use crate::gpu::pipelines::{PrimedPipelines, Targets};
use crate::ibl::skybox::SkyTargets;
use crate::motion;
use crate::passes::hiz::Culled;
use crate::passes::ssao::SsaoFrame;
use crate::postfx::effects::ssr;
use crate::timing::GpuPass;
use crate::{RenderView, Renderer};
use rusty_scene::ClearFlags;

#[derive(Clone, Copy)]
pub(crate) struct PassClear {
    pub color: Option<wgpu::Color>,
    pub flags: ClearFlags,
}

const BACKDROP: wgpu::Color = wgpu::Color {
    r: 0.06,
    g: 0.06,
    b: 0.08,
    a: 1.0,
};

impl PassClear {
    pub(crate) fn for_pass(is_first: bool, flags: ClearFlags, background: [f32; 3]) -> Self {
        let color = match flags {
            ClearFlags::Skybox => Some(BACKDROP),
            ClearFlags::SolidColor => {
                let [r, g, b] = background.map(f64::from);
                Some(wgpu::Color { r, g, b, a: 1.0 })
            }
            ClearFlags::DepthOnly if is_first => Some(BACKDROP),
            ClearFlags::DepthOnly => None,
        };
        Self { color, flags }
    }
}

pub(crate) struct ScenePassFrame {
    pub clear: PassClear,
    pub ssao: Option<SsaoFrame>,
    pub ssil: Option<crate::postfx::effects::ssil::SsilFrame>,
    pub surface_cache: Option<crate::postfx::effects::surface_cache::Eye>,
    pub base: bool,
    pub screen_space: bool,
    pub culled: Option<Culled>,
    pub floored: bool,
    pub stand_ins: Vec<(usize, u8)>,
}

impl ScenePassFrame {
    /// The stand-ins the depth prepass draws: the surface cache lights what is in that depth.
    pub(crate) fn stand_ins_laid(&self) -> &[(usize, u8)] {
        match self.surface_cache {
            Some(_) => &self.stand_ins,
            None => &[],
        }
    }

    pub(super) fn surface<'a>(&self, view: &'a RenderView) -> Option<[&'a wgpu::TextureView; 2]> {
        ssr::surface::views(&view.post_fx).filter(|_| self.base)
    }
}

pub(super) fn scene_targets<'a>(
    view: &'a RenderView,
    frame: &ScenePassFrame,
    clear: PassClear,
) -> Vec<Option<wgpu::RenderPassColorAttachment<'a>>> {
    let attachment = |view, clear_to| {
        Some(wgpu::RenderPassColorAttachment {
            depth_slice: None,
            view,
            resolve_target: None,
            ops: wgpu::Operations {
                load: clear
                    .color
                    .map_or(wgpu::LoadOp::Load, |_| wgpu::LoadOp::Clear(clear_to)),
                store: wgpu::StoreOp::Store,
            },
        })
    };
    let colour = attachment(
        &view.post_fx.scene_hdr.view,
        clear.color.unwrap_or(BACKDROP),
    );
    let velocity = view.post_fx.motion.target_view();
    let velocity = velocity.map(|v| attachment(v, motion::CLEAR));
    let surface = frame.surface(view).into_iter().flatten();
    let surface = surface.map(|v| attachment(v, ssr::surface::CLEAR));
    std::iter::once(colour)
        .chain(velocity)
        .chain(surface)
        .collect()
}

impl Renderer {
    pub(crate) fn execute_scene_pass(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        view: &mut RenderView,
        frame: &ScenePassFrame,
        solid_batches: &OpaqueBatches,
    ) -> wgpu::BindGroup {
        self.update_global_bind_group();
        let solids = (solid_batches, frame.culled.as_ref());
        let scene = self.record_screen_space(view, encoder, frame, solids);
        self.record_scene_pass(view, encoder, (frame, &scene), solid_batches);
        let velocity = view.post_fx.motion.target_view().is_some();
        let primed = self.primes(view, frame);
        debug_assert!(solid_batches.ranked_for(primed), "opaque order != priming");
        let counters = &mut self.frame_counters;
        counters.velocity_passes += u32::from(velocity);
        counters.primed_passes += u32::from(primed);
        counters.count_forward(solid_batches.iter(), primed);
        counters.count_forward(solid_batches.grass.batches.iter(), false);
        counters.ssr_surface_passes += u32::from(frame.surface(view).is_some());
        scene
    }

    fn record_scene_pass(
        &self,
        view: &RenderView,
        encoder: &mut wgpu::CommandEncoder,
        (frame, scene): (&ScenePassFrame, &wgpu::BindGroup),
        solid_batches: &OpaqueBatches,
    ) {
        let clear = frame.clear;
        let velocity = view.post_fx.motion.target_view();
        let primed = self.prime_depth(view, frame);
        let targets = scene_targets(view, frame, clear);
        let mut render_pass = encoder.counted_render_pass(&wgpu::RenderPassDescriptor {
            multiview_mask: None,
            label: Some("Scene Render Pass"),
            color_attachments: &targets,
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &view.depth_view,
                depth_ops: Some(wgpu::Operations {
                    load: match primed {
                        Some(_) => wgpu::LoadOp::Load,
                        None => crate::gpu::depth::CLEAR,
                    },
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            timestamp_writes: self.gpu_timer.writes(GpuPass::Forward),
            occlusion_query_set: None,
        });
        let surface = frame.surface(view).is_some();
        let drawn = Targets::of(velocity.is_some(), surface);
        let solid_pass = self.opaque_pass(view, frame, (drawn, primed));
        render_pass.set_bind_group(groups::GLOBAL, &self.global_bind_group, &[]);
        render_pass.set_bind_group(groups::SCENE, scene, &[]);
        let solids = (solid_batches, frame.culled.as_ref());
        self.draw_solids(&mut render_pass, solids, solid_pass);
        (self.stand_ins).draw(
            &mut render_pass,
            &frame.stand_ins,
            (drawn, frame.ssil.is_some(), frame.surface_cache.is_some()),
        );

        if clear.flags == ClearFlags::Skybox {
            let (sky, globals) = (&self.skybox_renderer, &self.global_bind_group);
            let targets = SkyTargets {
                velocity: velocity.is_some(),
                surface,
            };
            match (self.sky_fade.drawn(), &self.skybox_texture) {
                (Some(skies), _) => sky.draw_fade(&mut render_pass, globals, skies, targets),
                (None, Some(skybox_tex)) => {
                    sky.draw(&mut render_pass, globals, skybox_tex, targets)
                }
                (None, None) => sky.draw_gradient(&mut render_pass, globals, targets),
            }
        }
    }

    pub(super) fn opaque_pass<'a>(
        &'a self,
        view: &'a RenderView,
        frame: &ScenePassFrame,
        (drawn, primed): (Targets, Option<&'a PrimedPipelines>),
    ) -> SolidPass<'a> {
        let flipped = self.ssil_flipped(view, frame);
        if frame.ssil.is_some() {
            return SolidPass::Ssil(&self.ssil_pipelines, (drawn, primed.is_some()), flipped);
        }
        let velocity = |ssr| SolidPass::Velocity(&self.velocity_pipeline, primed, ssr, flipped);
        match drawn {
            Targets::Colour => {
                let forward = view.forward_pipeline(&self.render_pipeline);
                SolidPass::Opaque(forward, primed, flipped)
            }
            Targets::Velocity => velocity(false),
            Targets::Surface => velocity(true),
        }
    }

    fn prime_depth(&self, view: &RenderView, frame: &ScenePassFrame) -> Option<&PrimedPipelines> {
        self.primes(view, frame).then_some(&self.primed_pipelines)
    }

    pub(crate) fn primes(&self, view: &RenderView, frame: &ScenePassFrame) -> bool {
        let prepass = frame.screen_space || frame.culled.is_some() || frame.floored;
        self.primes_by(view, prepass)
    }

    /// `primes` were this frame's SSIL switched, all else the same.
    fn ssil_flipped(&self, view: &RenderView, frame: &ScenePassFrame) -> Flipped {
        let others = frame.ssao.is_some() || frame.surface_cache.is_some();
        let prepass = frame.ssil.is_none() || others || frame.culled.is_some() || frame.floored;
        Flipped {
            primed: self.primes_by(view, prepass),
        }
    }

    pub(crate) fn primes_by(&self, view: &RenderView, prepass: bool) -> bool {
        let on = self.depth_priming && self.priming_recommended;
        // A view's own forward pipeline (the shader preview) has no primed twin.
        on && prepass && !view.has_forward_override()
    }

    pub(crate) fn update_global_bind_group(&mut self) {
        let switched = self.spare_global_group.switched;
        if !self.global_bind_group_dirty && !switched {
            return;
        }
        let only_sky = !self.global_bind_group_dirty;
        self.global_bind_group_dirty = false;
        let sky = &self.sky_reflection;
        let panorama = self.skybox_texture.as_deref();
        let fading = self.sky_fade.view();
        let cube = &self.reflection_probes;
        let build = || {
            GlobalGroup {
                camera: &self.camera_buffer.uniform,
                lighting: &self.lighting_buffer,
                skybox: fading.unwrap_or_else(|| sky.view(panorama)),
                cube: &cube.view,
                clusters: &self.clusters,
                decals: &self.decals,
                lightmaps: self.lightmaps.binding(),
                fog_volume: self.fog_volume.view(),
                linear_clamp: &self.linear_clamp,
            }
            .create(&self.device, &self.camera_lighting_layout)
        };
        let slot = match fading {
            Some(_) => None,
            None => sky.procedural_slot(panorama),
        };
        let group = &mut self.global_bind_group;
        self.spare_global_group
            .replace(group, (slot, only_sky), build);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SET: [f32; 3] = [0.2, 0.4, 0.8];

    fn rgb(c: wgpu::Color) -> [f64; 3] {
        [c.r, c.g, c.b]
    }

    #[test]
    fn solid_color_clears_to_the_cameras_colour() {
        let clear = PassClear::for_pass(true, ClearFlags::SolidColor, SET);
        assert_eq!(rgb(clear.color.unwrap()), SET.map(f64::from));
        assert_eq!(clear.color.unwrap().a, 1.0);
    }

    #[test]
    fn skybox_and_the_first_depth_only_camera_keep_the_backdrop() {
        for (is_first, flags) in [
            (true, ClearFlags::Skybox),
            (false, ClearFlags::Skybox),
            (true, ClearFlags::DepthOnly),
        ] {
            let clear = PassClear::for_pass(is_first, flags, SET);
            assert_eq!(rgb(clear.color.unwrap()), rgb(BACKDROP), "{flags:?}");
        }
    }

    #[test]
    fn a_later_depth_only_camera_keeps_what_was_drawn() {
        assert!(PassClear::for_pass(false, ClearFlags::DepthOnly, SET)
            .color
            .is_none());
    }
}
