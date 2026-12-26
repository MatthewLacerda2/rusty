//! Each streamed texture's levels to keep: what it has, until the budget is short.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Levels kept above the screen size's need: a tiled surface reads finer than its bounds.
const MARGIN: f32 = 1.0;

/// Levels better off a giver must be: only a need changed by as much moves a level back.
const GAP: f32 = 2.0;

/// The largest texture side.
const MOST_PIXELS: f32 = 16384.0;

/// Past any drawn one's spare levels.
const UNSEEN: f32 = 1000.0;

pub(crate) struct Candidate {
    /// In texels.
    pub side: u32,
    pub dropped: u32,
    /// Once its read in flight installs: that room is taken.
    pub coming: Option<u32>,
    pub most: u32,
    /// Its largest use lately, in pixels; `None` unseen.
    pub pixels: Option<f32>,
    /// Drawn this frame and readable.
    pub grows: bool,
    pub levels: Vec<u64>,
}

impl Candidate {
    pub(crate) fn bytes(&self, dropped: u32) -> u64 {
        self.levels[dropped as usize..].iter().sum()
    }

    fn start(&self) -> u32 {
        self.coming.map_or(self.dropped, |c| c.min(self.dropped))
    }

    /// Levels beyond its need; negative when short.
    fn spare(&self, dropped: u32) -> f32 {
        match self.pixels {
            None => UNSEEN - dropped as f32,
            Some(px) => {
                let need = self.side as f32 / px.clamp(1.0, MOST_PIXELS);
                need.log2() - MARGIN - dropped as f32
            }
        }
    }

    fn lacks(&self, dropped: u32) -> bool {
        self.grows && dropped > 0 && self.spare(dropped) < 0.0
    }
}

#[derive(Debug, PartialEq)]
pub(crate) struct Plan {
    pub targets: Vec<u32>,
    pub over: bool,
}

pub(crate) fn keeps_all(candidates: &[Candidate], others: u64, budget: u64) -> bool {
    let held = candidates.iter().map(|c| c.bytes(c.start())).sum::<u64>();
    others + held <= budget && !candidates.iter().any(|c| c.lacks(c.start()))
}

/// In bytes; `others` do not stream.
pub(crate) fn plan(candidates: &[Candidate], others: u64, budget: u64) -> Plan {
    let targets: Vec<u32> = candidates.iter().map(Candidate::start).collect();
    let held = candidates.iter().zip(&targets).map(|(c, &t)| c.bytes(t));
    let mut room = Room {
        candidates,
        total: others + held.sum::<u64>(),
        budget,
        targets,
        givers: BinaryHeap::new(),
    };
    (0..candidates.len()).for_each(|at| room.may_give(at));
    while room.total > budget && room.take(f32::NEG_INFINITY).is_some() {}
    let over = room.total > budget;
    if !over {
        room.grow();
    }
    Plan {
        targets: room.targets,
        over,
    }
}

/// Stale once the target moved.
type Entry<S> = (S, Reverse<usize>, u32);

struct Room<'a> {
    candidates: &'a [Candidate],
    targets: Vec<u32>,
    total: u64,
    budget: u64,
    givers: BinaryHeap<Entry<Spare>>,
}

impl Room<'_> {
    fn spare(&self, at: usize) -> f32 {
        self.candidates[at].spare(self.targets[at])
    }

    fn may_give(&mut self, at: usize) {
        if self.targets[at] < self.candidates[at].most {
            let entry = (Spare(self.spare(at)), Reverse(at), self.targets[at]);
            self.givers.push(entry);
        }
    }

    fn take(&mut self, least: f32) -> Option<usize> {
        while let Some(&(Spare(spare), Reverse(at), target)) = self.givers.peek() {
            if target == self.targets[at] && spare < least {
                return None;
            }
            self.givers.pop();
            if target == self.targets[at] {
                self.total -= self.candidates[at].levels[target as usize];
                self.targets[at] += 1;
                self.may_give(at);
                return Some(at);
            }
        }
        None
    }

    fn give_back(&mut self, at: usize) {
        self.targets[at] -= 1;
        self.total += self.candidates[at].levels[self.targets[at] as usize];
        self.may_give(at);
    }

    fn grow(&mut self) {
        let mut lacking: BinaryHeap<Entry<Reverse<Spare>>> = BinaryHeap::new();
        let ask = |room: &Self, lacking: &mut BinaryHeap<_>, at: usize| {
            if room.candidates[at].lacks(room.targets[at]) {
                let spare = Reverse(Spare(room.spare(at)));
                lacking.push((spare, Reverse(at), room.targets[at]));
            }
        };
        (0..self.targets.len()).for_each(|at| ask(self, &mut lacking, at));
        while let Some((_, Reverse(at), target)) = lacking.pop() {
            if target != self.targets[at] {
                continue;
            }
            for moved in self.grant(at) {
                ask(self, &mut lacking, moved);
            }
        }
    }

    fn grant(&mut self, at: usize) -> Vec<usize> {
        let cost = self.candidates[at].levels[self.targets[at] as usize - 1];
        let least = self.spare(at) + GAP;
        let mut moved = Vec::new();
        while self.total + cost > self.budget {
            let Some(giver) = self.take(least) else {
                moved.into_iter().for_each(|m| self.give_back(m));
                return Vec::new();
            };
            moved.push(giver);
        }
        self.give_back(at);
        moved.push(at);
        moved
    }
}

#[derive(Clone, Copy)]
struct Spare(f32);

impl PartialEq for Spare {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other).is_eq()
    }
}

impl Eq for Spare {}

impl PartialOrd for Spare {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Spare {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.total_cmp(&other.0)
    }
}
