//! A white floor either side of a red wall the sun lights from the camera's side.

mod bounce;
mod chain;
mod change;
mod corner;
mod leaks;
mod levels;
mod light;
mod off;
mod pairing;
mod pool;
mod rings;
mod screen;
mod still;
mod switch;
mod trees;
mod uneven;
mod unseen;
#[cfg(feature = "dev")]
mod view;

use glam::{Quat, Vec3};

use super::targets::{Patch, SurfaceCache};
use super::uniform::{BOUNCES, RESTS};
use crate::test_gpu::ssil;
use crate::{RenderView, Renderer};
use rusty_components::Ssil;
use rusty_scene::create::{create_live_light, Primitive};
use rusty_scene::{Camera, Scene};

/// No light past its first bounce, nor patch rays met.
fn one_bounce(test: impl FnOnce()) {
    BOUNCES.set(1.0);
    test();
    BOUNCES.set(3.0);
}

/// Frames for every pixel to have asked, and each patch to settle.
const SETTLED: u32 = 96;

fn renderer() -> Option<Renderer> {
    ssil::renderer()
}

/// The volume's switch, in a scene of [`ssil::floor`]'s.
fn switch(scene: &mut Scene, on: bool) {
    for id in scene.world.ids_with_post_processing() {
        let mut volume = scene.world.post_processing_mut(id).unwrap();
        volume.surface_cache.active = on;
    }
}

/// A lone floor under no light but the ambient.
fn floor() -> Scene {
    let mut scene = ssil::floor(Ssil::default());
    switch(&mut scene, true);
    scene
}

fn sun(scene: &mut Scene, toward: Vec3) -> u32 {
    let sun = create_live_light(scene, "Sun", Primitive::DirectionalLight);
    let turn = Quat::from_rotation_arc(Vec3::NEG_Z, toward.normalize());
    scene.world.transform_mut(sun).unwrap().rotation = turn;
    sun
}

fn walled() -> (Scene, u32) {
    let mut scene = floor();
    scene.ambient_color = Vec3::ZERO;
    let wall = (Vec3::new(0.0, 1.5, -6.0), Vec3::new(6.0, 3.0, 0.2));
    ssil::block(&mut scene, "wall", wall, [1.0, 0.05, 0.05]);
    let sun = sun(&mut scene, Vec3::new(0.0, -0.5, -1.0));
    (scene, sun)
}

/// Over the wall, seeing the floor on both sides of it.
fn above() -> Camera {
    Camera::new(Vec3::new(0.0, 9.0, -5.0), -90.0, -80.0)
}

/// Up at the sky: no surface is seen.
fn away() -> Camera {
    Camera::new(Vec3::new(0.0, 9.0, -5.0), -90.0, 89.0)
}

fn frames(r: &mut Renderer, view: &mut RenderView, scene: &Scene, cam: &Camera, n: u32) {
    let out = view.color_target_view().unwrap();
    for _ in 0..n {
        r.render(view, scene, cam, &out, false);
    }
}

/// Every slot of the pool.
fn slots(r: &Renderer, view: &RenderView) -> Vec<Patch> {
    let cache = view.post_fx.targets.get::<SurfaceCache>().expect("runs");
    let bytes = crate::rays::probe::read(r, &cache.patches);
    bytemuck::pod_collect_to_vec(&bytes)
}

/// Those a camera saw.
fn patches(r: &Renderer, view: &RenderView) -> Vec<Patch> {
    let mut all = slots(r, view);
    all.retain(|p| p.seen > 0);
    all
}

impl Patch {
    /// `lighting::sh::sh1_irradiance`, along its own normal.
    fn irradiance(&self) -> Vec3 {
        let n = Vec3::from(self.normal);
        let read = |c: [f32; 4]| (c[0] + n.dot(Vec3::new(c[1], c[2], c[3]))).max(0.0);
        Vec3::from(self.light.map(read)) + Vec3::from(self.bounce.map(read))
    }

    fn at(&self) -> Vec3 {
        Vec3::from(self.position)
    }

    fn faces(&self, way: Vec3) -> bool {
        Vec3::from(self.normal).dot(way) > 0.99
    }
}

/// The mean of the floor's patches inside the box, and how many.
fn mean(patches: &[Patch], (lo, hi): (Vec3, Vec3)) -> (Vec3, usize) {
    let inside = |p: &&Patch| p.faces(Vec3::Y) && p.at().cmpge(lo).all() && p.at().cmple(hi).all();
    let all: Vec<Vec3> = (patches.iter().filter(inside))
        .map(Patch::irradiance)
        .collect();
    (
        all.iter().sum::<Vec3>() / all.len().max(1) as f32,
        all.len(),
    )
}
