//! An alpha emitter's particles are sorted back to front per camera ([`sort`]); additive ones
//! sum in any order and draw in slot order.
//! The adapter needs compute and vertex storage.

pub(crate) mod depth;
#[cfg(test)]
mod depth_tests;
pub(crate) mod dust;
pub(crate) mod emitter;
pub(crate) mod forces;
#[cfg(test)]
mod forces_tests;
mod layouts;
pub(crate) mod rays;
pub(crate) mod record;
pub(crate) mod solid;
pub(crate) mod sort;
#[cfg(test)]
mod twin;

use crate::gpu::groups;
use crate::gpu::ops::{CountedEncoder as _, CountedQueue as _};
use crate::gpu::pipelines::cache::CachedDevice as _;
use std::collections::{HashMap, HashSet};

use emitter::{EmitterBuffers, Work};
#[cfg(test)]
pub(crate) use layouts::{draw_layout_entries, step_layout_entries};
use layouts::{groups_of, layouts};
use record::GpuEmitter;
use solid::SolidPipelines;
use sort::SortPipelines;

use crate::gpu::pipelines::LazyCompute;
use crate::gpu::shaders::ShaderRegistry;
use crate::passes::particles::instance::emitter_light;
use crate::timing::GpuPass;
use crate::Renderer;
use rays::{Rays, StaticStep};
use rusty_components::particle::{CollisionSource, ParticleEmitterComponent};
use rusty_scene::{Scene, SceneId};

/// Renders with no draw before an emitter's buffers drop.
const IDLE_RENDERS: u32 = 600;

/// The traced step's: the tree takes `DRAW`'s index.
const TRACED_EMITTER: u32 = 0;

type Owed = ((SceneId, u32), Work, bool, (f64, glam::Vec3));

pub(crate) struct GpuParticles {
    step_layout: wgpu::BindGroupLayout,
    pub(crate) draw_layout: wgpu::BindGroupLayout,
    birth: LazyCompute,
    step: LazyCompute,
    static_step: StaticStep,
    pub(crate) depth_layout: wgpu::BindGroupLayout,
    no_depth: wgpu::BindGroup,
    pub(crate) dust_layout: wgpu::BindGroupLayout,
    sort: SortPipelines,
    solid: SolidPipelines,
    no_order: wgpu::Buffer,
    pub(crate) emitters: HashMap<(SceneId, u32), EmitterBuffers>,
}

impl GpuParticles {
    pub(crate) fn new(device: &wgpu::Device, registry: &mut ShaderRegistry) -> Self {
        let (step_layout, draw_layout) = layouts(device);
        let shader = registry.load(device, "particles_step.wgsl", "GPU Particle Step Shader");
        let depth_layout = depth::layout(device);
        let mut at = groups::draw_only(&step_layout);
        at[groups::GLOBAL as usize] = Some(&depth_layout);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("GPU Particle Step Pipeline Layout"),
            bind_group_layouts: &at,
            immediate_size: 0,
        });
        let pipeline = |entry: &'static str| {
            let (shader, layout) = (shader.clone(), layout.clone());
            LazyCompute::new(device, move |device| {
                device.cached_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                    label: Some(entry),
                    layout: Some(&layout),
                    module: &shader,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    cache: None,
                })
            })
        };
        Self {
            static_step: StaticStep::new(device, &step_layout),
            step_layout,
            draw_layout,
            birth: pipeline("cs_birth"),
            step: pipeline("cs_step"),
            no_depth: depth::none(device, &depth_layout),
            depth_layout,
            dust_layout: dust::dust_layout(device),
            sort: SortPipelines::new(device, registry),
            solid: SolidPipelines::new(device, registry),
            no_order: sort::no_order(device),
            emitters: HashMap::new(),
        }
    }

    pub(crate) fn lazy_computes(&self) -> impl Iterator<Item = &LazyCompute> {
        let step = [&self.birth, &self.step, self.static_step.warmed()];
        let step = step.into_iter().chain(self.solid.lazy_computes());
        step.chain(self.sort.lazy_computes())
    }

    /// Sets every group: a traced step rebinds both.
    fn dispatch(
        &self,
        pass: &mut wgpu::ComputePass<'_>,
        (group, depth): (&wgpu::BindGroup, &wgpu::BindGroup),
        work: &Work,
        tree: Option<&Rays>,
    ) {
        pass.set_bind_group(groups::GLOBAL, depth, &[]);
        pass.set_bind_group(groups::DRAW, group, &[]);
        if work.births > 0 {
            pass.set_pipeline(self.birth.get());
            // 64: `particles_step.wgsl`'s workgroup size, here and below.
            pass.dispatch_workgroups(work.births.div_ceil(64), 1, 1);
        }
        if let Some(slots) = work.step {
            match tree {
                Some((tree, path)) => {
                    pass.set_pipeline(self.static_step.get(*path));
                    pass.set_bind_group(TRACED_EMITTER, group, &[]);
                    pass.set_bind_group(crate::rays::GROUP, tree, &[]);
                }
                None => pass.set_pipeline(self.step.get()),
            }
            pass.dispatch_workgroups(slots.div_ceil(64), 1, 1);
        }
    }
}

impl Renderer {
    /// Once a frame, before any camera draws. Without `rays`, `Static` emitters meet `depth`.
    pub(crate) fn step_gpu_particles(
        &mut self,
        scene: &Scene,
        depth: Option<wgpu::BindGroup>,
        rays: Option<Rays>,
    ) {
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("GPU Particle Step Encoder"),
            });
        let mut owed: Vec<Owed> = Vec::new();
        let gpu = &mut self.particle_renderer.gpu;
        for e in gpu.emitters.values_mut() {
            e.idle += 1;
        }
        let mut kept = HashSet::new();
        for id in scene.world.ids_with_particles() {
            let Some(emitter) = scene.world.particles(id).filter(|e| e.on_gpu()) else {
                continue;
            };
            let key = (scene.id(), id);
            kept.insert(id);
            let sim = &emitter.runtime.gpu;
            // Not in Play (edit mode, or after Stop): nothing to keep.
            if !emitter.runtime.initialized {
                gpu.emitters.remove(&key);
                continue;
            }
            if !scene.world.is_active_in_hierarchy(id) {
                let dust = gpu.emitters.get_mut(&key).and_then(|e| e.dust.as_mut());
                dust.into_iter().for_each(dust::Dust::forget);
                continue;
            }
            let uniform = uniform_of(scene, id, &emitter);
            let traced =
                uniform.hit[0] > 0.0 && emitter.collision_source == CollisionSource::Static;
            let (device, queue) = (&self.device, &self.queue);
            let wants = emitter::wants(&emitter);
            let buffers = gpu
                .emitters
                .entry(key)
                .or_insert_with(|| EmitterBuffers::new(device, wants.1));
            buffers.idle = 0;
            if !solid::sorts(scene, &emitter) {
                buffers.sort = None;
            }
            buffers.hold_solid(device, &emitter);
            buffers.hold_dust(device, emitter.dissolves());
            let work = buffers.upload((device, queue, &mut encoder), sim, uniform, wants);
            owed.push((key, work, traced, (sim.time(), buffers.moved)));
        }
        let this = scene.id();
        gpu.emitters
            .retain(|k, e| (k.0 != this || kept.contains(&k.1)) && e.idle < IDLE_RENDERS);
        self.encode_gpu_steps(encoder, &owed, (depth, rays));
    }

    fn encode_gpu_steps(
        &mut self,
        mut encoder: wgpu::CommandEncoder,
        owed: &[Owed],
        (depth, rays): (Option<wgpu::BindGroup>, Option<Rays>),
    ) {
        let dispatches = owed
            .iter()
            .any(|(_, w, ..)| w.births > 0 || w.step.is_some());
        if !dispatches && !owed.iter().any(|(_, w, ..)| w.encoded) {
            return;
        }
        let pr = &mut self.particle_renderer;
        let (gpu, globals) = (&mut pr.gpu, &pr.globals_buffer);
        for (key, ..) in owed {
            if let Some(e) = gpu.emitters.get_mut(key) {
                if e.groups.is_none() {
                    e.groups = Some(groups_of(
                        &self.device,
                        (&gpu.step_layout, &gpu.draw_layout),
                        e,
                        (globals, &gpu.no_order),
                    ));
                }
            }
        }
        let measured = self.measure_solids(owed);
        let gpu = &self.particle_renderer.gpu;
        for (key, ..) in &measured {
            let solid = gpu.emitters.get(key).and_then(|e| e.solid.as_ref());
            solid.into_iter().for_each(|s| s.bounds.clear(&mut encoder));
        }
        if dispatches {
            let mut pass = encoder.counted_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("GPU Particle Step"),
                timestamp_writes: self.gpu_timer.compute_writes(GpuPass::Particles),
            });
            let depth = depth.as_ref().unwrap_or(&gpu.no_depth);
            for (key, work, traced, _) in owed {
                let Some((group, _)) = gpu.emitters.get(key).and_then(|e| e.groups.as_ref()) else {
                    continue;
                };
                let tree = rays.as_ref().filter(|_| *traced);
                gpu.dispatch(&mut pass, (group, depth), work, tree);
            }
            for (_, group, slots, _) in &measured {
                gpu.solid.run_bounds(&mut pass, group, *slots);
            }
        }
        self.ask_bounds(&mut encoder, &measured);
        let sent = (self.queue).counted_submit(std::iter::once(encoder.finish()));
        self.bounds_sent(&measured, &sent);
    }
}

fn uniform_of(scene: &Scene, id: u32, e: &ParticleEmitterComponent) -> GpuEmitter {
    let frame = e.gpu_space();
    GpuEmitter::new(
        e,
        frame,
        emitter_light(scene, e, scene.world.world_position(id)),
    )
}
