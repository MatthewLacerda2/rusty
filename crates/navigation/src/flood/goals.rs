//! The goals a flood stops at once it has settled them; one no link chain reaches is dropped.

use std::collections::BTreeSet;

use glam::Vec3;

use crate::poly::PolyRef;
use crate::{NavigationGraph, TileKey};

#[derive(Default)]
pub(super) struct Goals {
    /// The unsettled goals: polygon and point.
    left: Vec<(PolyRef, Vec3)>,
    any: bool,
    all: Vec<PolyRef>,
}

impl Goals {
    pub(super) fn new(nav: &NavigationGraph, from: PolyRef, points: &[Vec3]) -> Self {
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
            all: all.iter().map(|g| g.0).collect(),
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
