//! Which spaces get probes first: those actors reach, those seen from them, the rest.

use std::collections::VecDeque;

use glam::{Vec2, Vec3};

use super::fit::sees;
use super::spaces::Spaces;
use super::{Floors, VERTICAL_HEADROOM};
use crate::lightmap::Rays;
use rusty_scene::lighting::floor::FloorGrid;

/// Lowest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Rank {
    Other,
    Seen,
    Reached,
}

/// Places sight is tried from, a space.
const EYES: usize = 4;
const VIEWS: usize = 8;

/// Each floor: where, its height and what is over it.
pub(super) fn floors(grid: &FloorGrid) -> impl Iterator<Item = (Vec2, f32, f32)> + '_ {
    let lowest =
        (grid.cells.iter().enumerate()).filter_map(|(i, c)| c.map(|c| (i, c.floor, c.ceiling)));
    let upper = grid.upper.iter().map(|&(i, y)| (i, y, f32::INFINITY));
    let at = |i: usize| grid.centre(i % grid.width, i / grid.width);
    lowest.chain(upper).map(move |(i, y, top)| (at(i), y, top))
}

/// By space. With no navmesh, or no one on it, all are reached.
pub(super) fn of(spaces: &Spaces, rays: &Rays, floor: Option<&Floors>) -> Vec<Rank> {
    let all = vec![Rank::Reached; spaces.spaces.len()];
    let Some(floor) = floor.filter(|f| f.walked) else {
        return all;
    };
    let eyes = eyes(floor, spaces);
    if eyes.iter().all(Vec::is_empty) {
        return all;
    }
    seen(spaces, rays, eyes)
}

fn eyes(floor: &Floors, spaces: &Spaces) -> Vec<Vec<Vec3>> {
    let mut out = vec![Vec::new(); spaces.spaces.len()];
    for (at, y, ceiling) in floors(&floor.grid).chain(floor.waded.iter().copied()) {
        let eye = y.midpoint(ceiling.min(y + VERTICAL_HEADROOM));
        let eye = Vec3::new(at.x, eye, at.y);
        if let Some(space) = spaces.at(eye) {
            out[space].push(eye);
        }
    }
    for places in &mut out {
        let step = places.len().div_ceil(EYES).max(1);
        *places = places.iter().copied().step_by(step).collect();
    }
    out
}

/// Next to a reached space is seen; further on, what a ray from the way there meets.
fn seen(spaces: &Spaces, rays: &Rays, mut from: Vec<Vec<Vec3>>) -> Vec<Rank> {
    let mut doors = vec![Vec::new(); spaces.spaces.len()];
    for o in &spaces.openings {
        let [a, b] = o.spaces;
        doors[a].push((b, o.middle));
        doors[b].push((a, o.middle));
    }
    let mut rank: Vec<Rank> = (from.iter())
        .map(|eyes| match eyes.is_empty() {
            true => Rank::Other,
            false => Rank::Reached,
        })
        .collect();
    let mut queue = VecDeque::new();
    for s in 0..rank.len() {
        if rank[s] != Rank::Reached {
            continue;
        }
        for &(next, door) in &doors[s] {
            if rank[next] == Rank::Reached {
                continue;
            }
            if rank[next] == Rank::Other {
                rank[next] = Rank::Seen;
                queue.push_back(next);
            }
            let views: Vec<Vec3> = [door].into_iter().chain(from[s].clone()).collect();
            from[next].extend(views);
            from[next].truncate(VIEWS);
        }
    }
    while let Some(s) = queue.pop_front() {
        for &(next, _) in &doors[s] {
            if rank[next] != Rank::Other {
                continue;
            }
            let through = || doors[next].iter().map(|d| d.1);
            let met = |&v: &Vec3| {
                let mut at = through().chain([spaces.spaces[next].widest]);
                at.any(|to| sees(rays, v, to))
            };
            let views: Vec<Vec3> = from[s].iter().copied().filter(met).collect();
            if !views.is_empty() {
                from[next] = views;
                rank[next] = Rank::Seen;
                queue.push_back(next);
            }
        }
    }
    rank
}

#[cfg(test)]
#[path = "rank_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "rank_water_tests.rs"]
mod water_tests;
