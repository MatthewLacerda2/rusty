//! Test hooks: the six levels probe placement is measured on, drawn and solid.

use std::f32::consts::{PI, TAU};

use glam::{Quat, Vec3};

use rusty_scene::test_levels::block as solid;
use rusty_scene::Scene;

/// Each by its name; `flown` is placed without a navmesh.
pub fn six() -> [(&'static str, Scene); 6] {
    [
        ("shooter", shooter()),
        ("tiers", tiers()),
        ("curve", curve()),
        ("streets", streets(0.0)),
        ("streets turned", streets(PI / 6.0)),
        ("flown", flown()),
    ]
}

fn block(scene: &mut Scene, min: [f32; 3], max: [f32; 3]) -> u32 {
    solid(scene, "Block", Vec3::from(min), Vec3::from(max))
}

fn turned(scene: &mut Scene, at: Vec3, size: Vec3, turn: Quat) {
    let id = solid(scene, "Block", at - size * 0.5, at + size * 0.5);
    if let Some(mut t) = scene.world.transform_mut(id) {
        t.rotation = turn;
    }
}

/// Three rooms on a corridor, 2 m doorways, a roof 4 m up.
pub fn shooter() -> Scene {
    let mut scene = Scene::new();
    let s = &mut scene;
    block(s, [-0.3, -0.3, -0.3], [30.3, 0.0, 20.3]);
    block(s, [-0.3, 4.0, -0.3], [30.3, 4.3, 20.3]);
    for (lo, hi) in [
        ([-0.3, -0.3], [30.3, 0.0]),
        ([-0.3, 20.0], [30.3, 20.3]),
        ([-0.3, 0.0], [0.0, 20.0]),
        ([30.0, 0.0], [30.3, 20.0]),
        ([0.0, 7.7], [6.0, 8.0]),
        ([8.0, 7.7], [22.0, 8.0]),
        ([24.0, 7.7], [30.0, 8.0]),
        ([0.0, 12.0], [14.0, 12.3]),
        ([16.0, 12.0], [30.0, 12.3]),
        ([14.85, 0.0], [15.15, 7.7]),
    ] {
        block(s, [lo[0], 0.0, lo[1]], [hi[0], 4.0, hi[1]]);
    }
    for (x, z, h) in [
        (3.0, 3.0, 1.0),
        (10.0, 5.0, 1.5),
        (19.0, 2.0, 1.0),
        (26.0, 5.0, 2.0),
        (5.0, 16.0, 1.5),
        (12.0, 17.0, 1.0),
        (22.0, 15.0, 2.0),
    ] {
        block(s, [x, 0.0, z], [x + 1.5, h, z + 1.5]);
    }
    scene
}

const SIDES: usize = 24;

fn ring(scene: &mut Scene, (inner, outer): (f32, f32), (low, high): (f32, f32), arc: f32) {
    let sides = (SIDES as f32 * arc / TAU).round() as usize;
    for k in 0..sides {
        let turn = Quat::from_rotation_y((k as f32 + 0.5) / SIDES as f32 * TAU);
        let wide = 2.0 * outer * (PI / SIDES as f32).tan() + 0.1;
        let size = Vec3::new(outer - inner, high - low, wide);
        let at = Vec3::new((inner + outer) * 0.5, (low + high) * 0.5, 0.0);
        turned(scene, turn * at, size, turn);
    }
}

/// A round hall 20 m across and 18 m tall, galleries at three heights, ramps between.
pub fn tiers() -> Scene {
    let mut scene = Scene::new();
    let s = &mut scene;
    block(s, [-17.0, -0.3, -17.0], [17.0, 0.0, 17.0]);
    block(s, [-17.0, 18.0, -17.0], [17.0, 18.3, 17.0]);
    ring(s, (16.0, 16.5), (0.0, 18.0), TAU);
    for at in [6.0, 12.0] {
        ring(s, (10.0, 16.2), (at - 0.3, at), TAU);
    }
    let slope = (6.0f32).atan2(16.0);
    let long = 6.0f32.hypot(16.0) + 1.0;
    for (tier, side) in [(0.0, -1.0), (6.0, 1.0)] {
        let at = Vec3::new(2.4 * side, tier + 3.0 - 0.1, 4.0 * side);
        let size = Vec3::new(long, 0.2, 2.5);
        turned(s, at, size, Quat::from_rotation_z(-slope * side));
    }
    scene
}

/// Half a turn of corridor, 4 m wide, 3.5 m high, 20 m out.
pub fn curve() -> Scene {
    let mut scene = Scene::new();
    let s = &mut scene;
    ring(s, (17.7, 18.0), (0.0, 3.5), PI);
    ring(s, (22.0, 22.3), (0.0, 3.5), PI);
    ring(s, (17.7, 22.3), (-0.3, 0.0), PI);
    ring(s, (17.7, 22.3), (3.5, 3.8), PI);
    block(s, [17.7, 0.0, 0.0], [22.3, 3.5, 0.3]);
    block(s, [-22.3, 0.0, 0.0], [-17.7, 3.5, 0.3]);
    scene
}

/// Four by four towers of 9 to 45 m on 12 m streets.
pub fn streets(turn: f32) -> Scene {
    let mut scene = Scene::new();
    let turn = Quat::from_rotation_y(turn);
    let (block, street, n) = (18.0, 12.0, 4);
    let extent = n as f32 * (block + street) + street;
    let ground = Vec3::new(extent, 0.3, extent);
    turned(&mut scene, Vec3::Y * -0.15, ground, turn);
    for k in 0..n * n {
        let along = |i: usize| street + block * 0.5 + i as f32 * (block + street) - extent * 0.5;
        let tall = 9.0 + (k * 7 % 13) as f32 * 3.0;
        let at = Vec3::new(along(k % n), tall * 0.5, along(k / n));
        turned(&mut scene, turn * at, Vec3::new(block, tall, block), turn);
    }
    scene
}

/// Islands in the air, a tunnel through the largest.
pub fn flown() -> Scene {
    let mut scene = Scene::new();
    let s = &mut scene;
    for k in 0..8 {
        let turn = Quat::from_rotation_y(k as f32 * PI / 4.0);
        let at = turn * Vec3::new(28.0, 4.0 + (k * 5 % 8) as f32 * 4.0, 0.0);
        turned(s, at, Vec3::new(10.0, 3.0, 10.0), turn);
    }
    block(s, [-15.0, 0.0, -10.0], [15.0, 6.0, 10.0]);
    block(s, [-15.0, 6.0, -10.0], [15.0, 12.0, -4.0]);
    block(s, [-15.0, 6.0, 4.0], [15.0, 12.0, 10.0]);
    block(s, [-15.0, 12.0, -10.0], [15.0, 15.0, 10.0]);
    scene
}
