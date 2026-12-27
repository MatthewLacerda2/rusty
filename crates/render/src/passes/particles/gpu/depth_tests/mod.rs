//! Depth collision on a real adapter: one particle dropped on a floor a camera looks down
//! on, the frame rendered each tick and the particle read back from its buffer.

mod events;
mod hits;
mod ortho;
mod slopes;
mod traced;
mod two_sided;

use glam::{Quat, Vec3};

use super::forces_tests::read;
use super::record::GpuParticle;
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::particle::{EmitterFrame, ParticleEmitterComponent, ParticleSimulation};
use rusty_components::CollisionResponse;
use rusty_core::curve::Range;
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::{Camera, Scene};

const DT: f32 = 1.0 / 60.0;

/// A floor whose top is y = 0, seen from above and in front.
struct Rig {
    r: Renderer,
    view: RenderView,
    scene: Scene,
    camera: Camera,
    id: u32,
}

fn falling(response: CollisionResponse, bounciness: f32) -> ParticleEmitterComponent {
    ParticleEmitterComponent {
        simulation: ParticleSimulation::Gpu,
        collision: response,
        bounciness,
        lifetime: Range::constant(30.0),
        speed: Range::constant(3.0),
        direction: Vec3::NEG_Y,
        spread: 0.0,
        gravity: Vec3::new(0.0, -9.8, 0.0),
        ..Default::default()
    }
}

fn block(scene: &mut Scene, at: Vec3, size: Vec3) {
    let id = create_entity(scene, "Block", Some(Primitive::Box));
    let mut t = scene.world.transform_mut(id).expect("placed");
    (t.position, t.scale) = (at, size);
}

fn rig(e: ParticleEmitterComponent, at: Vec3, turned: Quat) -> Option<Rig> {
    let r = crate::test_gpu::headless_or_skip(128, 128)?;
    Some(build(r, e, at, turned))
}

fn build(r: Renderer, e: ParticleEmitterComponent, at: Vec3, turned: Quat) -> Rig {
    let view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, 128, 128);
    let mut scene = Scene::new();
    block(
        &mut scene,
        Vec3::new(0.0, -0.5, 0.0),
        Vec3::new(20.0, 1.0, 20.0),
    );
    let id = scene.add_entity("Emitter".to_string());
    scene.world.set_particles(id, Some(e));
    let frame = EmitterFrame::new(at, turned, Vec3::ONE);
    let mut held = scene.world.particles_mut(id).expect("emitter");
    held.carry_to(frame);
    held.emit_at(frame, 1);
    drop(held);
    let camera = Camera::new(Vec3::new(0.0, 4.0, 8.0), -90.0, -25.0);
    Rig {
        r,
        view,
        scene,
        camera,
        id,
    }
}

impl Rig {
    /// Another scene and view on the same renderer: a test holds one.
    fn again(self, e: ParticleEmitterComponent, at: Vec3) -> Rig {
        build(self.r, e, at, Quat::IDENTITY)
    }

    fn render(&mut self) {
        let out = self.view.color_target_view().expect("a target");
        (self.r).render(&mut self.view, &self.scene, &self.camera, &out, false);
    }

    fn tick(&mut self, ticks: u32) {
        let mut e = self.scene.world.particles_mut(self.id).expect("emitter");
        for _ in 0..ticks {
            e.runtime.gpu.step(DT);
        }
    }

    /// The particle where it is drawn, and its drawn velocity.
    fn particle(&self) -> (GpuParticle, Vec3, Vec3) {
        let held = &self.r.particle_renderer.gpu.emitters[&(self.scene.id(), self.id)];
        let p: GpuParticle = read(&self.r, &held.particles)[0];
        let frame = glam::Mat4::from_cols_array(&held.emitter.frame);
        let at = frame.transform_point3(Vec3::from(p.position));
        (p, at, frame.transform_vector3(Vec3::from(p.velocity)))
    }

    /// A frame a tick for `ticks`: the lowest height, and the highest upward speed.
    fn run(&mut self, ticks: u32) -> (f32, f32) {
        let (mut low, mut up) = (f32::MAX, f32::MIN);
        for _ in 0..ticks {
            self.tick(1);
            self.render();
            let (_, at, velocity) = self.particle();
            (low, up) = (low.min(at.y), up.max(velocity.y));
        }
        (low, up)
    }
}
