use glam::{Quat, Vec3};

use super::capture::CLEAR;
use super::level::Level;
use super::walls::Walls;
use super::{capture, turn, walls, ReflectionPlan};
use crate::placement::fit::{reflection_error, sequence, through_face};
use rusty_scene::ReflectionProbe;

/// Metres: a box off by more on the average is split.
pub const MOST_ERROR: f32 = 1.0;
/// Metres a box may pass a wall by.
pub const MOST_PAST: f32 = 2.0;
/// Of its error, the most parts keep.
const WORTH: f32 = 0.8;
const LOOKS: usize = 256;
const LEAST: usize = 24;
const LEAST_SIDE: f32 = 2.0;
/// Of a box's smaller side.
const BLEND: f32 = 0.15;
/// Of the opening to the next space.
const DOOR: f32 = 0.5;
const LEAST_BLEND: f32 = 0.1;
const PULLS: usize = 8;

pub(super) struct Fitted {
    pub space: usize,
    pub parts: Vec<ReflectionPlan>,
    /// Its one box.
    pub whole: ReflectionPlan,
    /// Metres of error a part saves.
    pub gain: f32,
}

struct Part {
    at: Vec<Vec3>,
    walls: Walls,
    plan: ReflectionPlan,
    error: f32,
    past: f32,
}

impl Part {
    /// At most 1 is good enough.
    fn off(&self) -> f32 {
        (self.error / MOST_ERROR).max(self.past / MOST_PAST)
    }
}

pub(super) fn fit(level: &Level, space: usize) -> Option<Fitted> {
    let whole = part(level, space, level.samples(space).to_vec())?;
    let (plan, error) = (whole.plan, whole.error);
    let parts = halve(level, space, whole);
    let all: usize = parts.iter().map(|p| p.at.len()).sum();
    let left: f32 = parts.iter().map(|p| p.error * p.at.len() as f32).sum();
    let gain = (error - left / all as f32) / (parts.len() - 1).max(1) as f32;
    let parts: Vec<ReflectionPlan> = (parts.iter())
        .map(|p| trimmed(level, p.plan, p.walls.flat))
        .collect();
    let whole = match parts[..] {
        [one] => one,
        // Known to fit badly: no wall counts as flat.
        _ => trimmed(level, plan, [false; 6]),
    };
    Some(Fitted {
        space,
        parts,
        whole,
        gain,
    })
}

fn halve(level: &Level, space: usize, whole: Part) -> Vec<Part> {
    if whole.off() <= 1.0 {
        return vec![whole];
    }
    let Some(halves) = cut(level, space, &whole) else {
        return vec![whole];
    };
    // Judged at the end: a ring's halves are as bad.
    let parts: Vec<Part> = (halves.into_iter())
        .flat_map(|p| halve(level, space, p))
        .collect();
    let left: f32 = parts.iter().map(|p| p.off() * p.at.len() as f32).sum();
    match left / whole.at.len() as f32 <= whole.off() * WORTH {
        true => parts,
        false => vec![whole],
    }
}

fn cut(level: &Level, space: usize, whole: &Part) -> Option<[Part; 2]> {
    let (size, back) = (
        whole.walls.max - whole.walls.min,
        whole.walls.turn.conjugate(),
    );
    let axis = size.max_position();
    if size[axis] < 2.0 * LEAST_SIDE {
        return None;
    }
    let middle = (whole.walls.min[axis] + whole.walls.max[axis]) * 0.5;
    let under = |p: &&Vec3| (back * **p)[axis] < middle;
    let (a, b): (Vec<Vec3>, Vec<Vec3>) = whole.at.iter().partition(under);
    if a.len().min(b.len()) < LEAST {
        return None;
    }
    Some([part(level, space, a)?, part(level, space, b)?])
}

fn part(level: &Level, space: usize, at: Vec<Vec3>) -> Option<Part> {
    let turn = turn::turn(level, space, &at);
    let walls = walls::around(level, space, &at, turn);
    let position = capture::point(level, space, &at, &walls)?;
    let shift = match turn == Quat::IDENTITY {
        true => Vec3::ZERO,
        false => position - turn.conjugate() * position,
    };
    let plan = ReflectionPlan {
        position,
        box_min: walls.min + shift,
        box_max: walls.max + shift,
        rotation: turn,
        box_projection: true,
        blend_distance: blend(level, space, &walls),
        importance: ReflectionProbe::default().importance,
    };
    let error = error(level, space, &at, &plan);
    let past = (0..6)
        .map(|f| past(level, walls.flat, &plan, f))
        .fold(0.0, f32::max);
    Some(Part {
        at,
        walls,
        plan,
        error,
        past,
    })
}

fn blend(level: &Level, space: usize, walls: &Walls) -> f32 {
    let size = walls.max - walls.min;
    let back = walls.turn.conjugate();
    let share = size.x.min(size.z) * BLEND;
    let near = |at: Vec3| {
        let at = back * at;
        at.distance(at.clamp(walls.min, walls.max)) <= share
    };
    let doors = (level.doors(space).iter()).filter(|d| near(d.0));
    (doors.map(|d| d.1 * DOOR).fold(share, f32::min)).max(LEAST_BLEND)
}

fn error(level: &Level, space: usize, at: &[Vec3], plan: &ReflectionPlan) -> f32 {
    let probe = plan.probe();
    let (mut sum, mut all) = (0.0, 0);
    for k in 0..LOOKS {
        let from = at[k * at.len() / LOOKS];
        let dir = sequence::direction(k, None);
        if probe.contains(from) && level.look(space, from, dir).is_some_and(|m| m.own) {
            sum += reflection_error(level.rays, &probe, from, dir);
            all += 1;
        }
    }
    sum / all.max(1) as f32
}

fn past(level: &Level, flat: [bool; 6], plan: &ReflectionPlan, face: usize) -> f32 {
    let mut lines = through_face(level.rays, &plan.probe(), face);
    lines.sort_by(|a, b| b.total_cmp(a));
    // Before a flat wall, one line stopped short met a pillar.
    lines.get(usize::from(flat[face])).copied().unwrap_or(0.0)
}

/// Pulls in the faces on no flat wall.
fn trimmed(level: &Level, mut plan: ReflectionPlan, flat: [bool; 6]) -> ReflectionPlan {
    for _ in 0..PULLS {
        let before = plan;
        for face in (0..6).filter(|&f| !flat[f]) {
            let over = past(level, flat, &plan, face) - MOST_PAST;
            let (axis, at) = (face / 2, plan.position);
            if over > 0.0 && face % 2 == 0 {
                plan.box_min[axis] = (plan.box_min[axis] + over).min(at[axis] - CLEAR);
            } else if over > 0.0 {
                plan.box_max[axis] = (plan.box_max[axis] - over).max(at[axis] + CLEAR);
            }
        }
        // One face moves the others' lines.
        if plan == before {
            break;
        }
    }
    let size = plan.box_max - plan.box_min;
    let share = size.x.min(size.z) * BLEND;
    plan.blend_distance = plan.blend_distance.min(share).max(LEAST_BLEND);
    plan
}
