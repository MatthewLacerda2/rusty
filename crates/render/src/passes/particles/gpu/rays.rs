//! The `Static` collision source: its pipelines and the frame's hold on the ray tree.

use rusty_components::particle::CollisionSource;
use rusty_components::ParticleEmitterComponent;
use rusty_scene::Scene;

use super::depth::responds;
use crate::gpu::pipelines::cache::CachedDevice as _;
use crate::gpu::pipelines::LazyCompute;
use crate::gpu::shaders::ShaderRegistry;
use crate::rays::Path;
use crate::Renderer;

/// The tree's group and the path whose pipeline takes it.
pub(crate) type Rays = (wgpu::BindGroup, Path);

const FILE: &str = "particles_step.wgsl";

/// `cs_step` under `STATIC_RAYS`, per path; only the device's best is warmed.
pub(super) struct StaticStep {
    best: (Path, LazyCompute),
    walk: LazyCompute,
    /// The scene whose `Static` emitters last traced its tree.
    rays_of: Option<rusty_scene::SceneId>,
}

impl StaticStep {
    pub(super) fn new(device: &wgpu::Device, step_layout: &wgpu::BindGroupLayout) -> Self {
        let best = Path::best(device);
        let at = |path| pipeline(device, step_layout.clone(), path);
        Self {
            best: (best, at(best)),
            walk: at(Path::Shader),
            rays_of: None,
        }
    }

    pub(super) fn get(&self, path: Path) -> &wgpu::ComputePipeline {
        match path == self.best.0 {
            true => self.best.1.get(),
            false => self.walk.get(),
        }
    }

    pub(super) fn warmed(&self) -> &LazyCompute {
        &self.best.1
    }
}

fn pipeline(device: &wgpu::Device, step: wgpu::BindGroupLayout, path: Path) -> LazyCompute {
    LazyCompute::new(device, move |device| {
        let mut registry = ShaderRegistry::new(rusty_shadergen::engine_shader_dir());
        let mut defines = vec!["STATIC_RAYS"];
        defines.extend(path.defines());
        let module = registry.load_with(device, (FILE, "GPU Particle Ray Step"), &defines);
        let tree = crate::rays::layout(device, path);
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("GPU Particle Ray Step Pipeline Layout"),
            bind_group_layouts: &[Some(&step), None, None, Some(&tree)],
            immediate_size: 0,
        });
        device.cached_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("cs_step, traced"),
            layout: Some(&layout),
            module: &module,
            entry_point: Some("cs_step"),
            compilation_options: Default::default(),
            cache: None,
        })
    })
}

fn traces(e: &ParticleEmitterComponent) -> bool {
    responds(e) && e.collision_source == CollisionSource::Static
}

fn wanted(scene: &Scene) -> bool {
    scene.world.ids_with_particles().into_iter().any(|id| {
        scene.world.particles(id).is_some_and(|e| traces(&e))
            && scene.world.is_active_in_hierarchy(id)
    })
}

impl Renderer {
    /// The static tree while an emitter traces it, shared with ray shading. Call after
    /// `begin_ray_shade`; `end_ray_shade` releases it.
    pub(crate) fn take_particle_rays(&mut self, scene: &Scene) -> Option<Rays> {
        let id = scene.id();
        if !wanted(scene) {
            // A render of another scene (the Inspector's preview) keeps the owner.
            let owner = self.particle_renderer.gpu.static_step.rays_of;
            if owner.is_some_and(|o| o == id || self.retained.scene(o).is_none()) {
                self.particle_renderer.gpu.static_step.rays_of = None;
            }
            return None;
        }
        let held = self.shaded_statics().or_else(|| {
            let taken = self.take_rays(scene, None)?;
            Some((taken.statics, taken.path))
        });
        self.particle_renderer.gpu.static_step.rays_of = held.is_some().then_some(id);
        held
    }

    /// Whether a `Static` emitter of the World traced its tree, so a joining piece is traced.
    pub(crate) fn particles_hold_rays(&self) -> bool {
        self.particle_renderer.gpu.static_step.rays_of.is_some()
    }
}
