use std::f32::consts::{FRAC_PI_4, TAU};

use glam::{Quat, Vec3};

use super::level::Level;

/// Points looked from, and level ways from each.
const POINTS: usize = 64;
const WAYS: usize = 12;
/// Of a normal's rise: past it, no wall.
const LEVEL: f32 = 0.3;
/// With fewer of its own than one look in this many, a crossing goes by others' walls.
const OWN: usize = 6;
/// Radians within which walls run one way.
const ONE_WAY: f32 = 0.02;
/// Of the walls' area: a round hall is not turned.
const COMMON: f32 = 0.25;
/// Metres past the points a wall is still about them.
const ABOUT: f32 = 1.0;

/// The yaw square with the walls around some points, by their area; exactly none where they
/// are square to the axes.
pub(super) fn turn(level: &Level, space: usize, at: &[Vec3]) -> Quat {
    let mut walls: Vec<(f32, f32, bool)> = Vec::new();
    let low = at.iter().copied().fold(Vec3::MAX, Vec3::min) - ABOUT;
    let high = at.iter().copied().fold(Vec3::MIN, Vec3::max) + ABOUT;
    let about = |p: Vec3| p.cmpge(low).all() && p.cmple(high).all();
    let step = at.len().div_ceil(POINTS).max(1);
    for (k, &from) in at.iter().step_by(step).enumerate() {
        for way in 0..WAYS {
            let (sin, cos) = ((way as f32 + (k % 7) as f32 / 7.0) / WAYS as f32 * TAU).sin_cos();
            let dir = Vec3::new(cos, 0.0, sin);
            let Some(met) = level.look(space, from, dir) else {
                continue;
            };
            let facing = -met.normal.dot(dir);
            if about(met.at) && met.normal.y.abs() < LEVEL && facing > 0.05 {
                walls.push((quarter(met.normal), met.t.powi(2) / facing, met.own));
            }
        }
    }
    let looks = at.len().div_ceil(step) * WAYS;
    if walls.iter().filter(|w| w.2).count() * OWN >= looks {
        walls.retain(|w| w.2);
    }
    match common(&walls) {
        Some(angle) if angle != 0.0 => Quat::from_rotation_y(-angle),
        _ => Quat::IDENTITY,
    }
}

/// Off the nearest axis.
fn quarter(normal: Vec3) -> f32 {
    let (mut x, mut z) = (normal.x, normal.z);
    if z.abs() > x.abs() {
        (x, z) = (z, -x);
    }
    (z / x).atan()
}

fn common(walls: &[(f32, f32, bool)]) -> Option<f32> {
    let (mut cos, mut sin, mut all) = (0.0, 0.0, 0.0);
    for &(angle, area, _) in walls {
        let (s, c) = (angle * 4.0).sin_cos();
        (cos, sin, all) = (cos + area * c, sin + area * s, all + area);
    }
    if cos.hypot(sin) <= all * COMMON {
        return None;
    }
    let mean = sin.atan2(cos) / 4.0;
    let off = |angle: f32| (angle - mean + FRAC_PI_4).rem_euclid(2.0 * FRAC_PI_4) - FRAC_PI_4;
    let mut by: Vec<(f32, f32, f32)> = walls.iter().map(|w| (off(w.0), w.0, w.1)).collect();
    by.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut left = all * 0.5;
    let middle = by.iter().find(|w| {
        left -= w.2;
        left <= 0.0
    })?;
    // Most walls run one way: that way, whatever crate stands askew.
    let same = (by.iter()).filter(|w| (w.0 - middle.0).abs() <= ONE_WAY);
    match same.map(|w| w.2).sum::<f32>() * 2.0 >= all {
        true => Some(middle.1),
        false => Some(mean),
    }
}
