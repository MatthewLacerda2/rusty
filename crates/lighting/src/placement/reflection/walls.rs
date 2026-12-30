use glam::{Quat, Vec3};

use super::level::Level;

/// Points looked from along each axis.
const POINTS: usize = 192;
/// Metres apart two looks meet one wall.
const ONE_WALL: f32 = 0.1;
/// Of the looks one way, how many must meet a wall.
const WALLED: f32 = 0.25;
/// Of those met, how many one flat wall takes.
const FLAT: f32 = 0.35;
/// How square a wall stands to its face.
const SQUARE: f32 = 0.7;

/// A box in the frame `turn` gives.
pub(super) struct Walls {
    pub turn: Quat,
    pub min: Vec3,
    pub max: Vec3,
    pub met: Vec<Vec3>,
    /// By face.
    pub flat: [bool; 6],
}

/// Each face is on the wall most looks meet or, with none, where the points end.
pub(super) fn around(level: &Level, space: usize, at: &[Vec3], turn: Quat) -> Walls {
    let back = turn.conjugate();
    let square = turn == Quat::IDENTITY;
    let local = |v: Vec3| if square { v } else { back * v };
    let half = level.spaces.cell() * 0.5;
    let wide = (back * Vec3::X).abs() + (back * Vec3::Z).abs();
    let reach = if square {
        Vec3::splat(half)
    } else {
        (wide + Vec3::Y) * half
    };
    let (mut min, mut max) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for &p in at {
        (min, max) = (min.min(local(p) - reach), max.max(local(p) + reach));
    }
    let from: Vec<Vec3> = (at.iter().step_by(at.len().div_ceil(POINTS).max(1)))
        .copied()
        .collect();
    let (edge, mut met, mut on) = ((min, max), Vec::new(), [false; 6]);
    for (axis, side) in (0..3).flat_map(|a| [(a, -1.0f32), (a, 1.0)]) {
        let dir = turn * (Vec3::AXES[axis] * side);
        let mut walls: Vec<(f32, Vec3)> = (from.iter())
            .filter_map(|&p| level.look(space, p, dir))
            .filter(|m| m.own && -m.normal.dot(dir) >= SQUARE)
            .map(|m| (local(m.at)[axis] * side, m.at))
            .collect();
        walls.sort_by(|a, b| a.0.total_cmp(&b.0));
        let end = if side < 0.0 {
            -edge.0[axis]
        } else {
            edge.1[axis]
        };
        let flat = flat(&walls).filter(|_| walls.len() as f32 >= from.len() as f32 * WALLED);
        on[axis * 2 + usize::from(side > 0.0)] = flat.is_some();
        let face = flat.map_or(end, |wall| wall.min(end + 2.0 * half));
        met.extend((walls.iter()).filter(|w| w.0 >= face - half).map(|w| w.1));
        if side < 0.0 {
            min[axis] = -face;
        } else {
            max[axis] = face;
        }
    }
    let middle = (min + max) * 0.5;
    (min, max) = (min.min(middle - half), max.max(middle + half));
    Walls {
        turn,
        min,
        max,
        met,
        flat: on,
    }
}

/// Where the wall that most of these, in order along their axis, are part of stands.
fn flat(walls: &[(f32, Vec3)]) -> Option<f32> {
    let (mut best, mut at) = (0, 0.0);
    let mut first = 0;
    for last in 0..walls.len() {
        while walls[last].0 - walls[first].0 > ONE_WALL {
            first += 1;
        }
        // Of two as wide, the outer.
        if last + 1 - first >= best {
            (best, at) = (last + 1 - first, walls[(first + last) / 2].0);
        }
    }
    (best as f32 >= walls.len() as f32 * FLAT).then_some(at)
}
