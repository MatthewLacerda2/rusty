use std::collections::VecDeque;

use rusty_core::collections::Map;
use rusty_lighting::placement::spaces::Spaces;

/// Metres: past it, points between them join two.
const FAR: f32 = 100.0;

/// The pairs of `points` that see each other, more points added where some of one zone's air
/// would else be reached by none.
pub(super) fn links(spaces: &Spaces, points: &mut Vec<usize>) -> Vec<[u32; 2]> {
    let mut out = Vec::new();
    let mut group: Vec<usize> = Vec::new();
    let mut done = 0;
    let mut shut = vec![false; points.len()];
    loop {
        for b in done..points.len() {
            group.push(b);
            for a in 0..b {
                let far = spaces.centre(points[a]).distance(spaces.centre(points[b]));
                if far <= FAR && spaces.sees(points[a], points[b]) {
                    out.push([a as u32, b as u32]);
                    let (from, to) = (root(&mut group, a), root(&mut group, b));
                    let least = from.min(to);
                    (group[from], group[to]) = (least, least);
                }
            }
        }
        done = points.len();
        shut.resize(done, false);
        let of: Vec<usize> = (0..done).map(|k| root(&mut group, k)).collect();
        let Some(alone) = smallest(&of, &shut) else {
            break;
        };
        match way(spaces, points, &of, alone) {
            Some(path) => bend(spaces, &path, points),
            None => shut[alone] = true,
        }
    }
    out.sort_unstable();
    out
}

fn root(group: &mut [usize], mut k: usize) -> usize {
    while group[k] != k {
        group[k] = group[group[k]];
        k = group[k];
    }
    k
}

/// Of the groups not known to be walled in, when there is another.
fn smallest(of: &[usize], shut: &[bool]) -> Option<usize> {
    let mut count = vec![0; of.len()];
    of.iter().for_each(|&g| count[g] += 1);
    let groups = || (0..of.len()).filter(|&g| count[g] > 0);
    if groups().nth(1).is_none() {
        return None;
    }
    groups()
        .filter(|&g| !shut[g])
        .min_by_key(|&g| (count[g], g))
}

/// The cells from one of `group`'s points to the nearest of another's.
fn way(spaces: &Spaces, points: &[usize], of: &[usize], group: usize) -> Option<Vec<usize>> {
    let mine = |k: &usize| of[*k] == group;
    let ends: Map<usize, ()> = ((0..points.len()).filter(|k| !mine(k)))
        .map(|k| (points[k], ()))
        .collect();
    let starts = (0..points.len()).filter(mine).map(|k| points[k]);
    let mut open: VecDeque<usize> = starts.collect();
    let mut from: Map<usize, usize> = open.iter().map(|&c| (c, c)).collect();
    let space = spaces.space_of(*open.front()?);
    while let Some(cell) = open.pop_front() {
        if ends.contains_key(&cell) {
            let mut path = vec![cell];
            let mut at = cell;
            while from[&at] != at {
                at = from[&at];
                path.push(at);
            }
            return Some(path);
        }
        let near = spaces.beside(cell).into_iter().flatten();
        for n in near.filter(|&n| spaces.space_of(n) == space) {
            from.entry(n).or_insert_with(|| {
                open.push_back(n);
                cell
            });
        }
    }
    None
}

/// Adds a point at each corner of the way, every one in sight of the last.
fn bend(spaces: &Spaces, path: &[usize], points: &mut Vec<usize>) {
    let far = |a: usize, b: usize| spaces.centre(a).distance(spaces.centre(b));
    let mut at = 0;
    while at + 1 < path.len() {
        let ahead = (at + 1..path.len())
            .take_while(|&k| far(path[at], path[k]) <= FAR && spaces.sees(path[at], path[k]));
        // A cell always sees the one beside it.
        at = ahead.last().unwrap_or(at + 1);
        if at + 1 < path.len() {
            points.push(path[at]);
        }
    }
}
