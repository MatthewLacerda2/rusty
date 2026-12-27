//! A `Gpu` mesh emitter on a real adapter: what its buffers hold, what each camera records.

mod draws;
#[cfg(feature = "dev")]
mod modes;
mod rest;
mod twin;
mod view;

use glam::{Quat, Vec3};

use crate::passes::particles::gpu::forces_tests::read;
use crate::passes::particles::gpu::record::GpuParticle;
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::particle::{EmitterFrame, ParticleEmitterComponent, ParticleSimulation};
use rusty_components::{MaterialAsset, ParticleRenderMode, RenderMode};
use rusty_core::curve::Range;
use rusty_scene::{Camera, Scene, SceneId};

const RES: u32 = 96;
const DT: f32 = 1.0 / 60.0;

struct Rig {
    r: Renderer,
    view: RenderView,
    scene: Scene,
    camera: Camera,
    id: u32,
}

/// Unit boxes that stand where they are born.
fn boxes(simulation: ParticleSimulation) -> ParticleEmitterComponent {
    let mut e = ParticleEmitterComponent {
        simulation,
        looping: false,
        burst_count: 0,
        gravity: Vec3::ZERO,
        speed: Range::constant(0.0),
        spread: 0.0,
        size: Range::constant(1.0),
        lifetime: Range::constant(1000.0),
        ..Default::default()
    };
    e.render.mode = ParticleRenderMode::Mesh;
    e.render.mesh = Some("Box".into());
    e
}

fn rig(e: ParticleEmitterComponent) -> Option<Rig> {
    let r = crate::test_gpu::headless_or_skip(RES, RES)?;
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let id = scene.add_entity("Chips".to_string());
    scene.world.set_particles(id, Some(e));
    let view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let camera = Camera::new(Vec3::new(0.0, 0.0, 8.0), -90.0, 0.0);
    Some(Rig {
        r,
        view,
        scene,
        camera,
        id,
    })
}

impl Rig {
    fn edit<T>(&mut self, f: impl FnOnce(&mut ParticleEmitterComponent) -> T) -> T {
        f(&mut self.scene.world.particles_mut(self.id).expect("an emitter"))
    }

    fn emit(&mut self, frame: EmitterFrame, count: u32) {
        self.edit(|e| {
            e.ensure_initialized();
            e.carry_to(frame);
            assert_eq!(e.emit_at(frame, count), count);
        });
    }

    fn emit_at(&mut self, at: Vec3, count: u32) {
        self.emit(EmitterFrame::new(at, Quat::IDENTITY, Vec3::ONE), count);
    }

    fn tick(&mut self) {
        self.edit(|e| e.runtime.gpu.step(DT));
    }

    fn render(&mut self) {
        let out = self.view.color_target_view().expect("a target");
        (self.r).render(&mut self.view, &self.scene, &self.camera, &out, false);
    }

    fn key(&self) -> (SceneId, u32) {
        (self.scene.id(), self.id)
    }

    fn particles(&self) -> Vec<GpuParticle> {
        let e = &self.r.particle_renderer.gpu.emitters[&self.key()];
        read(&self.r, &e.particles)
    }

    /// The last draw's index and instance counts.
    fn args(&self) -> [u32; 2] {
        let gpu = &self.r.particle_renderer.gpu;
        let args: Vec<u32> = read(&self.r, gpu.solid_draw(self.key()).expect("bound").1);
        [args[0], args[1]]
    }

    fn drawn(&self) -> u32 {
        self.r.frame_counters.particles_drawn
    }

    fn glass(&mut self) {
        let glass = MaterialAsset {
            render_mode: RenderMode::Transparent,
            ..Default::default()
        };
        self.scene.materials.insert("glass".into(), glass);
        self.edit(|e| e.render.material = Some("glass".into()));
    }
}
