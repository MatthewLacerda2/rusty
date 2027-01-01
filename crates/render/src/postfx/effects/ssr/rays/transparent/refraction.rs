//! *Ray-traced refraction*: the ray that leaves the nearest glass (`postfx/refraction_rays.wgsl`).
//! It reads no SSR target, so it runs with SSR off.

use super::covered::covered;
use super::targets::Lane;
use super::{RayPass, Traced, TransparentRays};
use crate::draw::batch::DrawBatch;
use crate::draw::camera::buffer::Slot;
use crate::draw::camera::CameraCtx;
use crate::gpu::bind_entry as entry;
use crate::gpu::layout_entries::{sampler_entry, texture_entry, uniform_entry};
use crate::gpu::ops::CountedDevice as _;
use crate::gpu::shaders::ShaderRegistry;
use crate::rays::hardware;
use crate::scene::RenderScene;
use crate::timing::GpuPass;
use crate::{Frustum, RenderView, Renderer};
use glam::Vec3;
use rusty_core::settings::quality::{RefractionQuality, MAX_RESOLUTION_DIVISOR};
use rusty_scene::{Camera, Scene};

pub(super) struct BentPass {
    inputs: wgpu::BindGroupLayout,
    pub(super) ray: RayPass,
}

impl BentPass {
    pub(super) fn new(
        device: &wgpu::Device,
        registry: &mut ShaderRegistry,
        (surface, shade): (&wgpu::BindGroupLayout, &wgpu::BindGroupLayout),
    ) -> Self {
        // `forward::bindings`' numbers.
        let inputs = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Refraction Rays Layout"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::FRAGMENT),
                texture_entry(17, wgpu::TextureViewDimension::D3),
                sampler_entry(18),
            ],
        });
        let file = "postfx/refraction_rays.wgsl";
        let shader = hardware::load(device, registry, file);
        let ray = RayPass::new(device, (file, &shader), [&inputs, surface, shade], 1);
        Self { inputs, ray }
    }
}

/// In `camera.view.y` (`forward/ssr_rays.wgsl`).
const SSR_SHIFT: u32 = 4;
const BENDS: u32 = 256;

/// Metres: `forward/refraction.wgsl`'s `STEP`, and what its `GROWTH` takes 48 steps to.
const STEP: f32 = 0.05;
const REACH: f32 = 273.0;

/// `StackShared::refraction`.
pub(crate) fn knobs(quality: RefractionQuality) -> ([u32; 2], f32) {
    (march(quality), ray_length(quality))
}

/// The steps and how each outgrows the last, for one reach whatever their count.
fn march(quality: RefractionQuality) -> [u32; 2] {
    let steps = quality.steps.clamp(1, 256);
    let reach = |growth: f32| {
        (0..steps)
            .fold((0.0, STEP), |(far, s), _| (far + s, s * growth))
            .0
    };
    let (mut low, mut high) = (1.0_f32, REACH / STEP);
    for _ in 0..40 {
        let middle = (low + high) * 0.5;
        match reach(middle) < REACH {
            true => low = middle,
            false => high = middle,
        }
    }
    [steps, low.to_bits()]
}

fn ray_length(quality: RefractionQuality) -> f32 {
    match quality.ray_length.is_nan() {
        true => 1.0,
        false => quality.ray_length.clamp(1.0, 500.0),
    }
}

pub(crate) fn divisor(quality: RefractionQuality, full: bool) -> Option<u32> {
    let divisor = quality.trace_resolution_divisor;
    (quality.active && full).then_some(divisor.clamp(1, MAX_RESOLUTION_DIVISOR))
}

/// Whether the scene holds one that traces, and a camera may see it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Glass {
    pub held: bool,
    pub in_view: bool,
}

impl Renderer {
    /// Where each that `camera` may see reaches: `None` where its shader may move a vertex
    /// anywhere.
    fn bending_in<'a>(
        &'a self,
        scene: &'a Scene,
        rs: &'a RenderScene,
        (camera, frustum): (&'a Camera, &'a Frustum),
    ) -> impl Iterator<Item = Option<(Vec3, Vec3)>> + 'a {
        let mask = camera.culling_mask;
        let drawn = (rs.bending()).filter(move |(_, o)| self.camera_draws(o, mask));
        let reach = drawn.map(|(id, o)| match o.moving {
            true => None,
            false => self.object_bounds(scene, id, o),
        });
        reach.filter(|b| b.is_none_or(|(min, max)| frustum.intersects_aabb(min, max)))
    }

    /// `cameras`: each with its aspect.
    pub(crate) fn traced_glass<'a>(
        &self,
        scene: &Scene,
        mut cameras: impl Iterator<Item = (&'a Camera, f32)>,
    ) -> Glass {
        let Some(rs) = self.retained.scene(scene.id()) else {
            return Glass::default();
        };
        if rs.bending().next().is_none() {
            return Glass::default();
        }
        let in_view = cameras.any(|(camera, aspect)| {
            let frustum = Frustum::from_view_proj(camera.build_view_projection(aspect));
            let mut seen = self.bending_in(scene, rs, (camera, &frustum));
            seen.next().is_some()
        });
        Glass {
            held: true,
            in_view,
        }
    }

    pub(super) fn bent_ray_inputs(
        &mut self,
        ctx: &CameraCtx,
        divisor: Option<u32>,
    ) -> Option<Traced> {
        let divisor = divisor?;
        let translucents = ctx.solids.draws.transparent.as_slice();
        let bends = |b: &&DrawBatch| b.key.traits.traces_refraction;
        let batches: Vec<DrawBatch> = translucents.iter().filter(bends).cloned().collect();
        if batches.is_empty() {
            return None;
        }
        let rs = self.retained.scene(ctx.scene.id())?;
        let seen = self.bending_in(ctx.scene, rs, (ctx.cam, &ctx.frustum));
        let covers = Some(covered(ctx.view_proj, seen)?);
        let (tree, shade) = self.ray_groups(true)?;
        let view = |v| wgpu::BindingResource::TextureView(v);
        let inputs = self.device.counted_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Refraction Rays"),
            layout: &self.post_passes.ssr.rays.transparent.bent.inputs,
            entries: &[
                entry(0, self.camera_buffer.uniform.as_entire_binding()),
                entry(17, view(self.fog_volume.view())),
                entry(18, wgpu::BindingResource::Sampler(&self.linear_clamp)),
            ],
        });
        Some(Traced {
            covers,
            divisor,
            inputs,
            shade,
            tree,
            batches,
        })
    }

    /// Leaves the camera's uniform saying where the rays are.
    pub(super) fn trace_bent(
        &self,
        ctx: &mut CameraCtx,
        view: &mut RenderView,
        at: (&TransparentRays, Lane),
        (traced, reflected): (&Traced, u32),
    ) {
        let timed = GpuPass::RefractionRays;
        let lanes = traced.divisor | reflected << SSR_SHIFT;
        ctx.uniform.view[1] = lanes | BENDS;
        let encoder = ctx.commands.encoder();
        let slot = (&self.queue, &mut *encoder);
        (self.camera_buffer).record(slot, Slot::BentSurface, &ctx.uniform);
        self.draw_transparent_surface(encoder, view, at, (&traced.batches, timed));
        ctx.uniform.view[1] = lanes;
        let slot = (&self.queue, &mut *encoder);
        (self.camera_buffer).record(slot, Slot::BentRays, &ctx.uniform);
        self.trace_lane(encoder, view, at, (traced, timed));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_march_reaches_as_far_whatever_its_steps() {
        let quality = |steps| RefractionQuality {
            active: true,
            steps,
            trace_resolution_divisor: 2,
            ray_length: 80.0,
        };
        let [_, growth] = march(quality(48));
        let growth = f32::from_bits(growth);
        assert!((growth - 1.15).abs() < 1e-3, "an unflagged one's: {growth}");
        for steps in [2, 32, 64, 256] {
            let [held, growth] = march(quality(steps));
            assert_eq!(held, steps);
            let growth = f32::from_bits(growth);
            let far: f32 = (0..steps).map(|i| STEP * growth.powi(i as i32)).sum();
            assert!((far / REACH - 1.0).abs() < 0.01, "{steps} steps: {far}");
        }
        for wild in [0, u32::MAX] {
            let [steps, growth] = march(quality(wild));
            assert!((1..=256).contains(&steps) && f32::from_bits(growth).is_finite());
        }
    }

    #[test]
    fn the_rays_run_only_where_the_preset_and_the_view_say_and_at_a_divisor_they_can() {
        let quality = |active, trace_resolution_divisor, ray_length| RefractionQuality {
            active,
            steps: 48,
            trace_resolution_divisor,
            ray_length,
        };
        assert_eq!(divisor(quality(true, 2, 80.0), true), Some(2));
        assert_eq!(divisor(quality(true, 0, 80.0), true), Some(1));
        assert_eq!(divisor(quality(true, 99, 80.0), true), Some(4));
        assert_eq!(divisor(quality(false, 2, 80.0), true), None);
        assert_eq!(divisor(quality(true, 2, 80.0), false), None);
        let long = |metres| ray_length(quality(true, 2, metres));
        assert_eq!([long(f32::NAN), long(1e9), long(80.0)], [1.0, 500.0, 80.0]);
    }
}
