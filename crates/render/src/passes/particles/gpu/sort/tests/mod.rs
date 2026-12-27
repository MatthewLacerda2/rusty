//! A `Gpu` emitter watched by a camera, its order and draw arguments read back.

mod blend;
mod order;

use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;

use crate::passes::particles::gpu::forces_tests::read;
use crate::passes::particles::gpu::record::GpuParticle;
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::particle::{ParticleEmitterComponent, ParticleSimulation};
use rusty_core::curve::{ColorRange, Range};
use rusty_scene::{Camera, Scene};

const RES: u32 = 64;
const DT: f32 = 1.0 / 60.0;

fn still(simulation: ParticleSimulation) -> ParticleEmitterComponent {
    ParticleEmitterComponent {
        simulation,
        looping: false,
        burst_count: 0,
        gravity: Vec3::ZERO,
        speed: Range::constant(0.0),
        spread: 0.0,
        size: Range::constant(1.0),
        lifetime: Range::constant(1000.0),
        ..Default::default()
    }
}

struct Rig {
    r: Renderer,
    view: RenderView,
    scene: Rc<RefCell<Scene>>,
    id: u32,
}

fn rig(e: ParticleEmitterComponent) -> Option<Rig> {
    let r = crate::test_gpu::headless_or_skip(RES, RES)?;
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let id = scene.add_entity("Smoke".to_string());
    scene.world.set_particles(id, Some(e));
    let view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    Some(Rig {
        r,
        view,
        scene: Rc::new(RefCell::new(scene)),
        id,
    })
}

/// A camera on the z axis, looking at the origin from `z`.
fn camera(z: f32) -> Camera {
    let yaw = if z > 0.0 { -90.0 } else { 90.0 };
    Camera::new(Vec3::new(0.0, 0.0, z), yaw, 0.0)
}

impl Rig {
    fn edit(&self, f: impl FnOnce(&mut ParticleEmitterComponent)) {
        let mut scene = self.scene.borrow_mut();
        f(&mut scene.world.particles_mut(self.id).expect("an emitter"));
    }

    /// `count` particles of `color`, born with the emitter standing at `at`.
    fn emit(&self, at: Vec3, color: [f32; 4], count: u32) {
        let mut scene = self.scene.borrow_mut();
        scene.world.transform_mut(self.id).expect("placed").position = at;
        let frame = scene.world.emitter_frame(self.id);
        let mut e = scene.world.particles_mut(self.id).expect("an emitter");
        e.color = ColorRange::constant(color);
        e.ensure_initialized();
        e.carry_to(frame);
        assert_eq!(e.emit_at(frame, count), count);
        e.runtime.gpu.step(DT);
    }

    fn render(&mut self, camera: &Camera) {
        let out = self.view.color_target_view().expect("a target");
        let scene = self.scene.borrow();
        (self.r).render(&mut self.view, &scene, camera, &out, false);
    }

    fn key(&self) -> (rusty_scene::SceneId, u32) {
        (self.scene.borrow().id(), self.id)
    }

    fn sorted(&self) -> bool {
        let held = self.r.particle_renderer.gpu.emitters.get(&self.key());
        held.is_some_and(|e| e.sort.is_some())
    }

    /// The indirect draw's instance count, and the slots it draws, first drawn first.
    fn drawn(&self) -> (u32, Vec<u32>) {
        let e = &self.r.particle_renderer.gpu.emitters[&self.key()];
        let sort = e.sort.as_ref().expect("sorted");
        let args: Vec<u32> = read(&self.r, &sort.args);
        assert_eq!([args[0], args[2], args[3], args[4]], [6, 0, 0, 0]);
        let pairs: Vec<[u32; 2]> = read(&self.r, &sort.order);
        let live = args[1] as usize;
        (args[1], pairs[..live].iter().map(|p| p[1]).collect())
    }

    fn particles(&self) -> Vec<GpuParticle> {
        let e = &self.r.particle_renderer.gpu.emitters[&self.key()];
        read(&self.r, &e.particles)
    }
}
