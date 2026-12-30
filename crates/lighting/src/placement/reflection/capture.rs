use glam::Vec3;

use super::level::Level;
use super::walls::Walls;

/// Metres a capture point keeps from geometry.
pub(super) const CLEAR: f32 = 0.5;
/// Places tried.
const TRIED: usize = 32;
/// Points of the walls each is scored by.
const SEEN: usize = 96;
/// Of the walls, what a place at the box's corner must see more than one at its middle.
const MIDDLE: f32 = 0.3;

/// Where most of the box's walls are seen from, near its middle: at eye height where an actor
/// may stand, else anywhere in the space. `None` where all of it is under water.
pub(super) fn point(level: &Level, space: usize, at: &[Vec3], walls: &Walls) -> Option<Vec3> {
    let middle = (walls.min + walls.max) * 0.5;
    let half = (walls.max - walls.min) * 0.5;
    let back = walls.turn.conjugate();
    let off = |p: Vec3| ((back * p - middle) / half).abs();
    let ours = |p: &Vec3| {
        off(*p).max_element() < 1.0 && level.dry(*p) && level.spaces.at(*p) == Some(space)
    };
    let eyes: Vec<Vec3> = (at.iter().filter_map(|&p| level.eyes(p)))
        .filter(ours)
        .collect();
    let places = match eyes.is_empty() {
        true => at.iter().copied().filter(ours).collect(),
        false => eyes,
    };
    let near = |p: &Vec3| (off(*p) * Vec3::new(1.0, 0.5, 1.0)).length();
    // The middle ones, and some all over.
    let mut tried: Vec<Vec3> = places.clone();
    tried.sort_by(|a, b| near(a).total_cmp(&near(b)));
    tried.truncate(TRIED / 2);
    tried.extend((places.iter()).step_by((places.len() * 2).div_ceil(TRIED).max(1)));
    let step = walls.met.len().div_ceil(SEEN).max(1);
    let mut best: Option<(bool, f32, Vec3)> = None;
    for p in tried {
        let clear = level.clear(p);
        let free = clear >= CLEAR;
        let score = match free {
            true => {
                let of = walls.met.iter().step_by(step);
                let seen = of.clone().filter(|&&w| level.sees(p, w)).count();
                seen as f32 / of.count().max(1) as f32 - near(&p) * MIDDLE
            }
            // With no clear place, the clearest.
            false => clear,
        };
        if best.is_none_or(|b| (free, score) > (b.0, b.1)) {
            best = Some((free, score, p));
        }
    }
    best.map(|b| b.2)
}
