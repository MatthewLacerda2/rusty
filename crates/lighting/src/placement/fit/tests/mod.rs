use glam::{Quat, Vec3};

use super::{FitScene, ReflectionFit};
use rusty_scene::test_levels::block;
use rusty_scene::{ReflectionProbe, ReflectionProbeSet, Scene};

mod light;
mod points;
mod reflection;
mod sheets;
mod walls;

const HALF: Vec3 = Vec3::new(5.0, 2.0, 4.0);

/// A closed room, 10 by 4 by 8 m inside, its middle at `at`.
fn room(scene: &mut Scene, at: Vec3) {
    for axis in 0..3 {
        for side in [-1.0f32, 1.0] {
            let (mut lo, mut hi) = (at - HALF - 0.5, at + HALF + 0.5);
            let face = at[axis] + HALF[axis] * side;
            (lo[axis], hi[axis]) = (face.min(face + 0.5 * side), face.max(face + 0.5 * side));
            block(scene, "Wall", lo, hi);
        }
    }
}

fn one_room() -> FitScene {
    let mut scene = Scene::new();
    room(&mut scene, Vec3::ZERO);
    FitScene::of(&scene)
}

fn exact() -> ReflectionProbe {
    ReflectionProbe::new(Vec3::ZERO, HALF)
}

fn fit(level: &FitScene, probes: Vec<ReflectionProbe>) -> ReflectionFit {
    level.reflections(&ReflectionProbeSet {
        probes,
        ..Default::default()
    })
}

fn yaw(degrees: f32) -> Quat {
    Quat::from_rotation_y(degrees.to_radians())
}
