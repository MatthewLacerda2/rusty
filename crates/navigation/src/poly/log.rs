//! Each polygon change bumps an epoch and logs its tiles: a held search that reached none goes on.

use std::collections::BTreeSet;

use crate::{NavigationGraph, TileKey};

const KEPT: usize = 64;

#[derive(Default)]
pub(crate) struct PolyLog {
    pub epoch: u64,
    /// `None`: every tile.
    changes: std::collections::VecDeque<(u64, Option<Vec<TileKey>>)>,
}

impl PolyLog {
    fn record(&mut self, tiles: Option<Vec<TileKey>>) {
        self.epoch = self.epoch.wrapping_add(1);
        self.changes.push_back((self.epoch, tiles));
        while self.changes.len() > KEPT {
            self.changes.pop_front();
        }
    }

    pub(crate) fn since(&self, epoch: u64) -> Option<BTreeSet<TileKey>> {
        let mut out = BTreeSet::new();
        let mut next = epoch.wrapping_add(1);
        if epoch == self.epoch {
            return Some(out);
        }
        for (e, tiles) in &self.changes {
            if *e < next {
                continue;
            }
            if *e != next {
                return None;
            }
            out.extend(tiles.as_deref()?);
            next = next.wrapping_add(1);
        }
        (next == self.epoch.wrapping_add(1)).then_some(out)
    }
}

impl NavigationGraph {
    /// Every writer of `polygons` calls it. The links land anew, and a way that appeared or
    /// went logs the tiles at both its ends, as `offmesh::index_links` does: a ladder a rebuilt
    /// floor drops reaches the untouched roof it led to.
    pub(crate) fn polygons_changed(&mut self, tiles: Option<Vec<TileKey>>) {
        let before = self.link_ways().clone();
        self.index_poly_links();
        let ways = before.symmetric_difference(self.link_ways());
        let ends: BTreeSet<TileKey> = ways.flat_map(|w| [w.0.tile, w.1.tile]).collect();
        let tiles = tiles.map(|t| {
            let mut all: BTreeSet<TileKey> = t.into_iter().collect();
            all.extend(ends);
            all.into_iter().collect()
        });
        self.poly_log.record(tiles);
    }

    /// The link moves out of `tiles` changed, their polygons did not.
    pub(crate) fn links_changed(&mut self, tiles: Vec<TileKey>) {
        self.poly_log.record(Some(tiles));
    }

    pub(crate) fn query_key(&self) -> (u64, u64) {
        (self.bake_generation, self.poly_log.epoch)
    }

    /// No full bake or cost change since `key`, nor a change on a tile in `reached`.
    pub(crate) fn untouched(&self, key: (u64, u64), reached: &BTreeSet<TileKey>) -> bool {
        if key == self.query_key() {
            return true;
        }
        let rebaked = key.0 == self.bake_generation || self.changes_since(key.0).is_some();
        let tiles = self.poly_log.since(key.1);
        rebaked && tiles.is_some_and(|t| t.is_disjoint(reached))
    }
}
