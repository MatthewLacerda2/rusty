//! A dissolving ball watched by a camera, its emitter's buffer read back: the mask is a ramp
//! round the ball, so each step of `amount` cuts another slice.

mod births;
mod glass;
mod life;
mod mesh;
mod shift;
mod skinned;

use std::cell::RefCell;
use std::rc::Rc;

use glam::Vec3;

use crate::gpu::pipelines::surface::cut_depth_tests::dissolve;
use crate::gpu::pipelines::surface::mask_tests::Dissolve;
use crate::passes::particles::gpu::forces_tests::read;
use crate::passes::particles::gpu::record::GpuParticle;
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_components::particle::{EmitShape, ParticleEmitterComponent, ParticleSimulation};
use rusty_core::curve::Range;
use rusty_scene::create::{create_entity, create_live_light, Primitive};
use rusty_scene::{Camera, Scene};

const RES: u32 = 96;
const DT: f32 = 1.0 / 60.0;

fn dust(density: f32) -> ParticleEmitterComponent {
    ParticleEmitterComponent {
        simulation: ParticleSimulation::Gpu,
        shape: EmitShape::Dissolve { density },
        max_particles: 20_000,
        lifetime: Range::constant(1000.0),
        speed: Range::constant(0.0),
        spread: 0.0,
        size: Range::constant(1.0),
        ..Default::default()
    }
}

struct Rig {
    r: Renderer,
    view: RenderView,
    scene: Rc<RefCell<Scene>>,
    camera: Camera,
    look: Dissolve,
    ball: u32,
}

fn rig(tag: &str, e: ParticleEmitterComponent) -> Option<Rig> {
    let r = crate::test_gpu::headless_or_skip(RES, RES)?;
    let ramp = image::RgbaImage::from_fn(256, 4, |x, _| {
        let v = x.min(254) as u8;
        image::Rgba([v, v, v, 255])
    });
    let look = Dissolve::with_mask(tag, &ramp);
    let mut scene = Scene::new();
    scene.skybox_path = String::new();
    let sun = create_live_light(&mut scene, "Sun", Primitive::DirectionalLight);
    scene.world.transform_mut(sun).expect("a sun").rotation =
        glam::Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    let ball = create_entity(&mut scene, "Ball", Some(Primitive::Sphere));
    scene.world.transform_mut(ball).expect("a ball").scale = Vec3::splat(2.0);
    crate::test_gpu::paint(&mut scene, ball, |v| match v.position[0] < 0.0 {
        true => [255, 0, 0, 255],
        false => [0, 0, 255, 255],
    });
    let key = scene.ensure_material_key(ball).expect("a material");
    let material = scene.materials.get_mut(&key).expect("a material");
    (material.shader, material.roughness) = (Some(look.shader.clone()), 1.0);
    scene.world.set_particles(ball, Some(e));
    let view = RenderView::offscreen(&r.device, OFFSCREEN_FORMAT, RES, RES);
    let rig = Rig {
        r,
        view,
        scene: Rc::new(RefCell::new(scene)),
        camera: Camera::new(Vec3::new(0.0, 0.0, 4.0), -90.0, 0.0),
        look,
        ball,
    };
    rig.tick();
    Some(rig)
}

impl Rig {
    /// As the particle system does, for the emitter alone.
    fn tick(&self) {
        let mut scene = self.scene.borrow_mut();
        let frame = scene.world.emitter_frame(self.ball);
        let mut e = scene.world.particles_mut(self.ball).expect("an emitter");
        e.ensure_initialized();
        e.carry_to(frame);
        e.runtime.gpu.step(DT);
    }

    fn render(&mut self) {
        let out = self.view.color_target_view().expect("a target");
        let scene = self.scene.borrow();
        (self.r).render(&mut self.view, &scene, &self.camera, &out, false);
    }

    /// A frame drawn at `amount`, a tick after the last.
    fn frame(&mut self, amount: f32) {
        self.tick();
        dissolve(&self.scene, self.ball, &self.look, amount);
        self.render();
    }

    fn edit(&mut self, f: impl FnOnce(&mut ParticleEmitterComponent)) {
        let scene = &mut *self.scene.borrow_mut();
        f(&mut scene.world.particles_mut(self.ball).expect("an emitter"));
    }

    fn living(&self) -> Vec<GpuParticle> {
        let key = (self.scene.borrow().id(), self.ball);
        let Some(held) = self.r.particle_renderer.gpu.emitters.get(&key) else {
            return Vec::new();
        };
        let all: Vec<GpuParticle> = read(&self.r, &held.particles);
        all.into_iter().filter(GpuParticle::alive).collect()
    }

    fn count(&self) -> usize {
        self.living().len()
    }
}
