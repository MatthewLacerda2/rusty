//! `h(p)` is the least straight distance from an entry point to an unsettled goal; every move
//! costs at least the distance it covers, so `h` never overestimates. It is shrunk by
//! [`Goals::slack`] against `f32` rounding. A settled goal raises `h`, but keys already in the
//! heap are not re-keyed: they stay lower bounds.

use std::collections::BTreeSet;

use glam::Vec3;

use crate::poly::PolyRef;
use crate::{NavigationGraph, TileKey};

#[derive(Default)]
pub(super) struct Goals {
    /// The unsettled goals: polygon and point.
    left: Vec<(PolyRef, Vec3)>,
    any: bool,
    keep: f32,
    all: Vec<PolyRef>,
}

impl Goals {
    pub(super) fn new(nav: &NavigationGraph, from: PolyRef, points: &[Vec3], bound: f32) -> Self {
        let all: Vec<(PolyRef, Vec3)> = points
            .iter()
            .filter_map(|&p| nav.snap(p).map(|r| (r, nav.point_on(r, p))))
            .collect();
        let mut kept: Vec<PolyRef> = all.iter().map(|g| g.0).collect();
        nav.retain_reachable(from, &mut kept);
        Self {
            left: all
                .iter()
                .copied()
                .filter(|g| kept.contains(&g.0))
                .collect(),
            any: !all.is_empty(),
            keep: (1.0 - Self::slack(bound)).max(0.0),
            all: all.iter().map(|g| g.0).collect(),
        }
    }

    pub(super) fn slack(bound: f32) -> f32 {
        4.0 * f32::EPSILON * (bound + 4.0)
    }

    pub(super) fn h(&self, p: Vec3) -> f32 {
        let least = (self.left.iter())
            .map(|&(_, g)| p.distance(g))
            .fold(f32::INFINITY, f32::min);
        match least.is_finite() {
            true => least * self.keep,
            false => 0.0,
        }
    }

    pub(super) fn settle(&mut self, r: PolyRef) {
        self.left.retain(|g| g.0 != r);
    }

    pub(super) fn done(&self) -> bool {
        self.any && self.left.is_empty()
    }

    pub(super) fn tiles(&self) -> BTreeSet<TileKey> {
        self.all.iter().map(|r| r.tile).collect()
    }
}
