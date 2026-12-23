//! Greedy: of dropping a part, boxing it, or boxing two together, the step that changes least
//! of what is seen per triangle saved.

use glam::Vec3;

use super::parts::{box_triangles, covered, Part};
use super::surface;

/// It looks at every pair: more parts are first merged region by region.
const MAX_PARTS: usize = 2048;

#[derive(Clone, Copy)]
enum Step {
    Drop,
    /// With itself: the box around it.
    Box(usize),
}

#[cfg(test)]
std::thread_local! {
    pub(super) static LOOKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

type Scored = (f32, Step);

#[derive(Clone, Copy)]
enum Goal {
    Triangles(usize),
    Parts(usize),
}

pub(super) fn to_budget(positions: &[[f32; 3]], parts: Vec<Part>, budget: usize) -> Vec<Part> {
    let parts = thinned(positions, parts, MAX_PARTS);
    Merge::new(positions, parts, Goal::Triangles(budget)).run()
}

fn thinned(positions: &[[f32; 3]], mut parts: Vec<Part>, keep: usize) -> Vec<Part> {
    if parts.len() <= keep {
        return parts;
    }
    if parts.len() <= MAX_PARTS {
        return Merge::new(positions, parts, Goal::Parts(keep)).run();
    }
    let middle = |p: &Part| (p.min + p.max) * 0.5;
    let low = parts.iter().map(middle).fold(Vec3::INFINITY, Vec3::min);
    let high = parts.iter().map(middle).fold(Vec3::NEG_INFINITY, Vec3::max);
    let axis = (high - low).max_position();
    parts.sort_by(|a, b| middle(a)[axis].total_cmp(&middle(b)[axis]));
    let far = parts.split_off(parts.len() / 2);
    let half = (keep / 2).max(1);
    let mut out = thinned(positions, parts, half);
    out.extend(thinned(positions, far, half));
    out
}

struct Merge<'a> {
    positions: &'a [[f32; 3]],
    goal: Goal,
    parts: Vec<Option<Part>>,
    triangles: usize,
    left: usize,
    best: Vec<Scored>,
    /// Its partner is gone: its score is a floor for the real one, looked up on its turn.
    stale: Vec<bool>,
}

impl<'a> Merge<'a> {
    fn new(positions: &'a [[f32; 3]], parts: Vec<Part>, goal: Goal) -> Self {
        let mut merge = Self {
            positions,
            goal,
            triangles: parts.iter().map(Part::triangles).sum(),
            left: parts.len(),
            best: Vec::new(),
            stale: vec![false; parts.len()],
            parts: parts.into_iter().map(Some).collect(),
        };
        if !merge.done() {
            merge.best = (0..merge.left).map(|i| merge.best_step(i)).collect();
        }
        merge
    }

    fn done(&self) -> bool {
        match self.goal {
            Goal::Triangles(most) => self.triangles <= most,
            Goal::Parts(most) => self.left <= most,
        }
    }

    fn run(mut self) -> Vec<Part> {
        while !self.done() {
            let left = (0..self.parts.len()).filter(|&i| self.parts[i].is_some());
            let cheapest = left.min_by(|&a, &b| self.best[a].0.total_cmp(&self.best[b].0));
            let Some(i) = cheapest.filter(|&i| self.best[i].0.is_finite()) else {
                break;
            };
            if self.stale[i] {
                self.best[i] = self.best_step(i);
                self.stale[i] = false;
                continue;
            }
            match self.best[i].1 {
                Step::Drop => self.drop_part(i),
                Step::Box(j) => match self.thin_ground([i, j]) {
                    Some(ground) => self.changed(ground, ground),
                    None => self.join(i, j),
                },
            }
        }
        self.parts.into_iter().flatten().collect()
    }

    fn thin_ground(&mut self, of: [usize; 2]) -> Option<usize> {
        let Goal::Triangles(most) = self.goal else {
            return None;
        };
        let over = self.triangles - most;
        of.into_iter().find(|&i| {
            let Some(part) = &self.parts[i] else {
                return false;
            };
            let had = part.triangles();
            let fewer = surface::fewer(self.positions, part, had.saturating_sub(over));
            let Some(fewer) = fewer else {
                return false;
            };
            self.triangles -= had - fewer.triangles();
            self.parts[i] = Some(fewer);
            true
        })
    }

    fn take(&mut self, i: usize) -> Option<Part> {
        let part = self.parts[i].take()?;
        self.triangles -= part.triangles();
        self.left -= 1;
        Some(part)
    }

    fn drop_part(&mut self, i: usize) {
        let Some(gone) = self.take(i) else { return };
        let reach = |p: &Part| covered(p.min.min(gone.min), p.max.max(gone.max)).element_sum();
        let others =
            (self.parts.iter_mut().enumerate()).filter_map(|(j, p)| Some((j, p.as_mut()?)));
        let nearest = others.min_by(|a, b| reach(a.1).total_cmp(&reach(b.1)));
        if let Some((j, near)) = nearest {
            near.lost += gone.seen + gone.lost;
            self.changed(j, i);
        }
    }

    fn join(&mut self, i: usize, j: usize) {
        let Some(part) = self.take(i) else { return };
        let other = self.take(j);
        let made = part.boxed_with(other.as_ref());
        self.triangles += made.triangles();
        self.left += 1;
        self.parts[i] = Some(made);
        self.changed(i, j);
    }

    fn changed(&mut self, i: usize, gone: usize) {
        self.best[i] = self.best_step(i);
        self.stale[i] = false;
        for k in (0..self.parts.len()).filter(|&k| k != i) {
            if self.parts[k].is_none() {
                continue;
            }
            let partner = matches!(self.best[k].1, Step::Box(j) if j == i || j == gone);
            let lost = partner || self.stale[k];
            let now = self.box_step(k, i);
            if now.0 < self.best[k].0 || lost && now.0 == self.best[k].0 {
                self.best[k] = now;
                self.stale[k] = false;
            } else if lost {
                self.stale[k] = true;
            }
        }
    }

    fn best_step(&self, i: usize) -> Scored {
        #[cfg(test)]
        LOOKS.set(LOOKS.get() + 1);
        let dropped = match &self.parts[i] {
            Some(p) if !p.pinned => {
                let covers = (p.seen + p.lost).element_sum();
                score(covers, p.triangles() as f32)
            }
            _ => f32::INFINITY,
        };
        let boxes = (0..self.parts.len()).map(|j| self.box_step(i, j));
        boxes.fold((dropped, Step::Drop), |a, b| if b.0 < a.0 { b } else { a })
    }

    fn box_step(&self, i: usize, j: usize) -> Scored {
        let never = (f32::INFINITY, Step::Box(j));
        let (Some(a), Some(b)) = (&self.parts[i], &self.parts[j]) else {
            return never;
        };
        let around = covered(a.min.min(b.min), a.max.max(b.max));
        let (shown, triangles) = match i == j {
            true => (a.seen + a.lost, a.triangles()),
            false => (
                a.seen + a.lost + b.seen + b.lost,
                a.triangles() + b.triangles(),
            ),
        };
        // A box of its own box would be taken for ever.
        let useless = triangles <= box_triangles(around) || matches!(self.goal, Goal::Parts(_));
        if i == j && useless {
            return never;
        }
        let mut added = (around - shown).max(Vec3::ZERO).element_sum();
        if matches!(self.goal, Goal::Parts(_)) {
            // Nothing thins ground here.
            added += a.buried() + b.buried();
        }
        let saved = triangles as f32 - box_triangles(around) as f32;
        (score(added, saved), Step::Box(j))
    }
}

/// Two small parts may save nothing by merging and still go first: a floor of tiles becomes
/// one sheet, not a few tiles of it.
fn score(changed: f32, saved: f32) -> f32 {
    changed / saved.max(0.5)
}
