pub(crate) mod buffer;
pub(crate) mod passes;
mod stage;
mod stages;

use super::pass::ScenePassFrame;
use super::resources::SolidResources;
use super::stack::StackPass;
use crate::clusters::ClusterGrid;
use crate::gpu::commands::Commands;
use crate::gpu::uniforms::FogUniform;
use crate::lod::LodSelection;
use crate::passes::particles::ParticleDraws;
use crate::passes::ssao::SsaoPlan;
use crate::postfx::effects::ssil::{SsilFrame, SsilView};
use crate::postfx::effects::surface_cache;
use crate::postfx::effects::taa::jitter::jittered;
use crate::postfx::effects::volumetric_fog::{self, VolumetricPlan, VolumetricView};
use crate::{CameraUniform, Frustum, RenderView, Renderer};
pub(crate) use passes::CAMERA_PASSES;
use rusty_scene::{Camera, ClearFlags, Scene};

/// Measured: one submit at the camera's end made frames 25–42% longer on the wall. No stage
/// relies on these: the order check (`draw::graph::order`) holds the list with none.
pub(crate) const EARLY_FLUSHES: [&str; 2] = ["occlusion", "scene"];

pub(crate) fn flushes_after(flushes: crate::EarlyFlushes, name: &str) -> bool {
    EARLY_FLUSHES[..flushes.count()].contains(&name)
}

pub(crate) type CameraPass = fn(&mut Renderer, &mut RenderView, &mut CameraCtx);

pub(crate) struct CameraCtx<'a> {
    pub scene: &'a Scene,
    pub cam: &'a Camera,
    pub stack: &'a StackPass<'a>,
    pub is_first: bool,
    pub is_last: bool,
    pub overlay: bool,
    pub view_proj: glam::Mat4,
    pub base_view_proj: glam::Mat4,
    pub frustum: Frustum,
    pub clusters: ClusterGrid,
    pub fog: FogUniform,
    pub ssao: Option<SsaoPlan>,
    pub ssil: Option<SsilFrame>,
    pub surface_cache: Option<surface_cache::Eye>,
    pub volumetric: Option<VolumetricView>,
    pub traces: bool,
    pub lod: LodSelection,
    pub uniform: CameraUniform,
    pub cull_why: rusty_core::frame_stats::CullWhy,
    pub solids: SolidResources,
    /// The scene pass's frame and group, for the `debris` stage to draw more of it.
    pub scene_pass: Option<(ScenePassFrame, wgpu::BindGroup)>,
    pub effects: ParticleDraws,
    pub commands: Commands,
}

pub(crate) struct StackShared {
    pub aspect: f32,
    pub view_projs: Vec<glam::Mat4>,
    pub prev_view_projs: Vec<glam::Mat4>,
    /// `Scene::shader_time`, or zero in a bake capture (`CaptureMode::shader_time`).
    pub time: f32,
    pub prev_time: f32,
    pub taa: crate::postfx::effects::taa::TaaFrame,
    pub fog: FogUniform,
    pub ssao: Option<SsaoPlan>,
    pub ssil: Option<SsilView>,
    pub volumetric: Option<VolumetricView>,
    /// Whether this view's base camera runs its surface cache.
    pub surface_cache: bool,
    pub ssr_march: [f32; 4],
    /// *Ray-traced refraction*'s march (`refraction::march`) and its rays' length.
    pub refraction: ([u32; 2], f32),
}

impl<'a> CameraCtx<'a> {
    pub(crate) fn new(
        scene: &'a Scene,
        stack: &'a StackPass<'a>,
        shared: &StackShared,
        (idx, commands, lod): (usize, Commands, LodSelection),
    ) -> Self {
        let cam = &stack.stack[idx];
        let unjittered = shared.view_projs[idx];
        let view_proj = jittered(unjittered, shared.taa.jitter);
        let clusters = ClusterGrid::new(cam, shared.aspect);
        let overlay = is_overlay(idx == 0, cam.clear_flags);
        let (march, traces) = ssr_march(idx == 0, shared.ssr_march);
        let ssil = SsilFrame::for_camera(shared.ssil.filter(|_| idx == 0), view_proj, cam);
        let surface_cache = (idx == 0 && shared.surface_cache).then(|| surface_cache::Eye {
            view_proj,
            position: cam.position,
            forward: cam.forward(),
        });
        let volumetric = volumetric_fog::for_camera(shared.volumetric, idx == 0);
        let plan = volumetric.as_ref().map(|(plan, _)| plan);
        let bounces = ssil.map_or(0, |s| s.plan.bounces);
        let lit = [bounces > 0, surface_cache.is_some(), bounces > 1];
        let at = (idx, view_proj);
        let uniform = uniform(cam, stack, shared, at, (&clusters, march, plan, lit));
        Self {
            scene,
            cam,
            stack,
            is_first: idx == 0,
            is_last: idx + 1 == stack.stack.len(),
            overlay,
            view_proj,
            base_view_proj: shared.view_projs[0],
            // Drawn jittered under TAA; culled through the unjittered matrix.
            frustum: Frustum::from_view_proj(unjittered),
            fog: shared.fog,
            ssao: shared.ssao.filter(|_| !overlay),
            traces,
            ssil,
            surface_cache,
            volumetric,
            lod,
            uniform,
            clusters,
            cull_why: Default::default(),
            solids: SolidResources::default(),
            scene_pass: None,
            effects: ParticleDraws::default(),
            commands,
        }
    }

    pub(crate) fn screen_space(&self) -> bool {
        self.ssao.is_some() || self.ssil.is_some() || self.surface_cache.is_some()
    }
}

/// `lit`: whether SSIL's bounce and the surface cache light its opaque pass, and whether SSIL
/// bounces on.
fn uniform(
    cam: &Camera,
    stack: &StackPass,
    shared: &StackShared,
    (idx, view_proj): (usize, glam::Mat4),
    (clusters, ssr, plan, lit): (&ClusterGrid, [f32; 4], Option<&VolumetricPlan>, [bool; 3]),
) -> CameraUniform {
    let [ssil, surface_cache, onward] = lit.map(|on| f32::from(u8::from(on)));
    let jitter = shared.taa.jitter;
    let [steps, growth] = shared.refraction.0;
    CameraUniform {
        view_proj: view_proj.to_cols_array(),
        camera_pos: cam.position.to_array(),
        time: shared.time,
        fog: shared.fog,
        clusters: clusters.uniform(),
        prev_view_proj: shared.prev_view_projs[idx].to_cols_array(),
        stack: [idx as f32, shared.prev_time, jitter.x, jitter.y],
        inv_view_proj: view_proj.inverse().to_cols_array(),
        ssr,
        ssil: [ssil, surface_cache, onward, 0.0],
        lod: [
            shared.taa.mip_bias,
            shared.taa.pattern_shift,
            shared.refraction.1,
            0.0,
        ],
        volumetric: VolumetricPlan::camera_slot(plan),
        view: [stack.view_mode.shader_id(), 0, steps, growth],
    }
}

pub(crate) fn is_overlay(is_first: bool, clear_flags: ClearFlags) -> bool {
    !is_first && clear_flags == ClearFlags::DepthOnly
}

pub(crate) fn ssr_march(is_first: bool, march: [f32; 4]) -> ([f32; 4], bool) {
    let march = if is_first { march } else { [0.0; 4] };
    (march, march[0] > 0.0)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "encoder_gpu_tests.rs"]
mod encoder_gpu_tests;

#[cfg(all(test, feature = "dev"))]
mod view_mode;

#[cfg(test)]
thread_local! {
    pub(crate) static SPLIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
pub(crate) fn split_stages() -> bool {
    SPLIT.with(std::cell::Cell::get)
}
