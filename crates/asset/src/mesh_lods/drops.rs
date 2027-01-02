//! Where thinning cannot reach a level's target, whole pieces go, the one whose loss shows least
//! first, for good.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use glam::Vec3;

use super::cover::Cover;
use super::held::{self, Held};
use super::lost;
use super::pieces::Pieces;
use super::source::Source;

/// A level of up to this much over its target was reached by thinning.
const REACHED: f32 = 1.25;
pub(super) struct Drops<'a> {
    source: &'a Source<'a>,
    pieces: &'a Pieces<'a>,
    gone: Vec<bool>,
    /// Per piece left: its points, and the corners of the dropped ones it is nearest to.
    held: Vec<Vec<Held>>,
}

impl<'a> Drops<'a> {
    pub fn of(source: &'a Source, pieces: &'a Pieces) -> Self {
        let gone = vec![false; pieces.count()];
        Self {
            source,
            pieces,
            gone,
            held: Vec::new(),
        }
    }

    pub fn any(&self) -> bool {
        self.gone.contains(&true)
    }

    pub fn is_gone(&self, triangle: &[u32]) -> bool {
        self.gone[self.pieces.piece(triangle) as usize]
    }

    #[cfg(test)]
    pub fn drop_piece(&mut self, piece: u32) {
        self.gone[piece as usize] = true;
    }

    pub fn left_of(&self, run: &[u32]) -> Vec<u32> {
        let left = run.chunks_exact(3).filter(|t| !self.is_gone(t));
        left.flatten().copied().collect()
    }

    pub fn reach(&mut self, level: &mut [Vec<u32>], target: usize) {
        let mut left = level.iter().map(Vec::len).sum::<usize>() / 3;
        if self.pieces.count() < 2 || left as f32 <= target as f32 * REACHED {
            return;
        }
        let mut triangles = vec![0; self.pieces.count()];
        for t in level.iter().flat_map(|run| run.chunks_exact(3)) {
            triangles[self.pieces.piece(t) as usize] += 1;
        }
        let mut cover = Cover::of(self.source, self.pieces, level);
        let mut all = std::mem::take(&mut self.held);
        if all.is_empty() {
            all = held::points(self.source, self.pieces);
        }
        // Thinning moved what is left.
        all.iter_mut().flatten().for_each(|of| of.nearest = None);
        // Costs only grow as pieces go, so a stale one is a lower bound.
        let shown = self.pieces.shown().iter().enumerate();
        let mut queue: BinaryHeap<Reverse<(u32, u32)>> = shown
            .filter(|&(piece, _)| triangles[piece] > 0)
            .map(|(piece, width)| Reverse((width.to_bits(), piece as u32)))
            .collect();
        while left > target {
            let Some(Reverse((known, piece))) = queue.pop() else {
                break;
            };
            let next = queue
                .peek()
                .map_or(f32::MAX, |next| f32::from_bits(next.0 .0));
            let held = &mut all[piece as usize];
            let cost = self.cost(&cover, held, (piece, f32::from_bits(known)), next);
            if cost > next {
                // Infinite: nothing is near, so it stays.
                if cost.is_finite() {
                    queue.push(Reverse((cost.to_bits(), piece)));
                }
                continue;
            }
            let held = std::mem::take(held);
            self.gone[piece as usize] = true;
            left -= triangles[piece as usize];
            cover.remove(piece);
            self.hand_over(&cover, (piece, held), &mut all);
        }
        self.held = all;
        for run in level {
            *run = self.left_of(run);
        }
    }

    /// The point that passes `enough` is asked first next time.
    fn cost(
        &self,
        cover: &Cover,
        held: &mut [Held],
        (piece, known): (u32, f32),
        enough: f32,
    ) -> f32 {
        let mut worst = known;
        for at in 0..held.len() {
            held[at].ask(&self.gone, cover, piece);
            worst = worst.max(held[at].far);
            if worst > enough {
                held.swap(0, at);
                break;
            }
        }
        worst
    }

    /// Corners are enough to order by: `lost` asks it all.
    fn hand_over(&self, cover: &Cover, (piece, held): (u32, Vec<Held>), to: &mut [Vec<Held>]) {
        let (own, passed): (Vec<Held>, Vec<Held>) = held.into_iter().partition(|of| !of.passed);
        let mut corners: Vec<usize> = (0..8)
            .filter_map(|side| {
                let toward = lost::corner((Vec3::NEG_ONE, Vec3::ONE), side);
                let along = |at: &usize| own[*at].point.0.dot(toward);
                (0..own.len()).max_by(|a, b| along(a).total_cmp(&along(b)))
            })
            .collect();
        corners.sort_unstable();
        corners.dedup();
        let own = corners.into_iter().map(|at| own[at].clone());
        for mut of in own.chain(passed) {
            of.ask(&self.gone, cover, piece);
            if let Some(heir) = of.nearest.take() {
                of.passed = true;
                to[heir as usize].push(of);
            }
        }
    }

    pub fn error(&self, level: &[Vec<u32>], least: f32) -> f32 {
        lost::error((self.source, self.pieces), &self.gone, level, least)
    }
}
