//! A streamed piece's tile: one sync reads the scene for it, a worker builds it, and it lands
//! [`LANDS_AFTER`] syncs later, never sooner: the same on every machine.

use std::thread::{Builder, JoinHandle};

use super::{Built, CellRect, Plan};
use crate::{NavigationGraph, TileKey};
use rusty_scene::Scene;

/// A sync that lands a tile still being built waits for it. The slowest tiles of the full-size
/// city take 45 ms in a container, and ticks run back to back come 6 ms apart.
pub(crate) const LANDS_AFTER: u64 = 16;

pub(crate) struct Ahead {
    pub key: TileKey,
    rect: CellRect,
    plan: Plan,
    lands: u64,
    built: JoinHandle<Built>,
}

impl Ahead {
    /// Its links read cells past the tile.
    pub fn links_read(&self, changed: &[CellRect]) -> bool {
        let hit = |r: CellRect| changed.iter().any(|c| c.intersection(r).is_some());
        self.plan.link_reads().any(hit)
    }

    pub fn rect(&self) -> CellRect {
        self.rect
    }
}

impl NavigationGraph {
    /// `false`: no thread started, so the tile is left as it was.
    pub(in crate::bake) fn start_tile(&mut self, scene: &Scene, key: TileKey) -> bool {
        let Some(rect) = self.tiles.rect(key) else {
            return false;
        };
        let Some(plan) = self.plan(scene, &[rect]) else {
            return false;
        };
        let sources = self.sources(scene, &plan);
        let (keys, links) = (plan.keys.clone(), plan.links.clone());
        let build = move || sources.build(&keys, links, &mut |_| {});
        let Ok(built) = Builder::new().name("nav-tile".into()).spawn(build) else {
            return false;
        };
        let lands = self.polygon_builds.syncs + LANDS_AFTER;
        self.polygon_builds.ahead.push_back(Ahead {
            key,
            rect,
            plan,
            lands,
            built,
        });
        true
    }

    /// One starts a sync, so no two are due together.
    pub(in crate::bake) fn land_tile(&mut self) -> Option<CellRect> {
        let builds = &mut self.polygon_builds;
        let now = builds.syncs;
        let ahead = builds.ahead.pop_front_if(|a| a.lands <= now)?;
        builds.waiting.remove(&ahead.key);
        let built = match ahead.built.join() {
            Ok(built) => built,
            Err(panic) => std::panic::resume_unwind(panic),
        };
        self.land(built, ahead.plan);
        Some(ahead.rect)
    }
}
