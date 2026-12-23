//! Greedy: of dropping a part, boxing it, or boxing two together, the step that changes the
//! least of what is seen per triangle it saves, until the budget is met.

use glam::Vec3;

use super::parts::{covered, Part};
use super::MIN_TRIANGLES;

/// Merging looks at every pair, so past this many parts the least seen are dropped first.
const MAX_PARTS: usize = 2048;

#[derive(Clone, Copy)]
enum Step {
    Drop,
    /// With itself: the box around it.
    Box(usize),
}

type Scored = (f32, Step);

pub(super) fn to_budget(mut parts: Vec<Part>, budget: usize) -> Vec<Part> {
    drop_least_seen(&mut parts);
    let mut total: usize = parts.iter().map(Part::triangles).sum();
    let mut parts: Vec<Option<Part>> = parts.into_iter().map(Some).collect();
    let mut best: Vec<Scored> = (0..parts.len()).map(|i| best_step(&parts, i)).collect();
    while total > budget {
        let left = (0..parts.len()).filter(|&i| parts[i].is_some());
        let Some(i) = left.min_by(|&a, &b| best[a].0.total_cmp(&best[b].0)) else {
            break;
        };
        let Some(part) = parts[i].take() else { break };
        total -= part.triangles();
        let (gone, boxed) = match best[i].1 {
            Step::Drop => (i, false),
            Step::Box(j) => {
                let other = parts[j].take();
                total -= other.as_ref().map_or(0, Part::triangles);
                let made = part.boxed_with(other.as_ref());
                total += made.triangles();
                parts[i] = Some(made);
                (j, true)
            }
        };
        for k in 0..parts.len() {
            if parts[k].is_none() {
                continue;
            }
            let stale = matches!(best[k].1, Step::Box(j) if j == i || j == gone);
            if k == i || stale {
                best[k] = best_step(&parts, k);
            } else if boxed {
                best[k] = lesser(best[k], box_step(&parts, k, i));
            }
        }
    }
    parts.into_iter().flatten().collect()
}

fn drop_least_seen(parts: &mut Vec<Part>) {
    if parts.len() <= MAX_PARTS {
        return;
    }
    let seen = |p: &Part| match p.pinned {
        true => f32::INFINITY,
        false => p.seen.element_sum(),
    };
    parts.sort_by(|a, b| seen(b).total_cmp(&seen(a)));
    parts.truncate(MAX_PARTS);
}

fn best_step(parts: &[Option<Part>], i: usize) -> Scored {
    let dropped = match &parts[i] {
        Some(p) if !p.pinned => score(p.seen.element_sum(), p.triangles() as f32),
        _ => f32::INFINITY,
    };
    let boxes = (0..parts.len()).map(|j| box_step(parts, i, j));
    boxes.fold((dropped, Step::Drop), lesser)
}

/// The first of two equals.
fn lesser(a: Scored, b: Scored) -> Scored {
    if b.0 < a.0 {
        b
    } else {
        a
    }
}

fn box_step(parts: &[Option<Part>], i: usize, j: usize) -> Scored {
    let never = (f32::INFINITY, Step::Box(j));
    let (Some(a), Some(b)) = (&parts[i], &parts[j]) else {
        return never;
    };
    let around = covered(a.min.min(b.min), a.max.max(b.max));
    let (shown, triangles) = match i == j {
        true => (a.seen, a.triangles()),
        false => (a.seen + b.seen, a.triangles() + b.triangles()),
    };
    // A box of its own box would be taken for ever.
    if i == j && triangles <= MIN_TRIANGLES {
        return never;
    }
    let added = (around - shown).max(Vec3::ZERO).element_sum();
    let saved = triangles as f32 - MIN_TRIANGLES as f32;
    (score(added, saved), Step::Box(j))
}

/// Two parts too small to save a triangle still merge, last: fewer parts are left to merge.
fn score(changed: f32, saved: f32) -> f32 {
    match saved > 0.0 {
        true => changed / saved,
        false => f32::MAX / 2.0,
    }
}
