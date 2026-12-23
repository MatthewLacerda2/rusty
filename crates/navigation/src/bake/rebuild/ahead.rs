//! A tile rebuilt over two syncs: its spans on the first, its polygons on a worker meanwhile. The
//! second waits for them, so what lands, and when, is the same on every machine.

use std::collections::BTreeSet;
use std::thread::{Builder, JoinHandle};

use super::{CellRect, Meshes, Plan, Scratch};
use crate::{NavigationGraph, TileKey};
use rusty_scene::Scene;

pub(crate) struct Ahead {
    pub key: TileKey,
    rect: CellRect,
    plan: Plan,
    polygons: JoinHandle<(Scratch, Meshes)>,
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
        let spans = self.scratch_for(scene, &plan, &mut |_| {});
        let keys: BTreeSet<TileKey> = plan.keys.clone();
        let polygons = move || {
            let meshes = spans.eroded.tile_meshes(&keys);
            (spans, meshes)
        };
        let started = Builder::new().name("nav-tile".into()).spawn(polygons);
        let ahead = started.map(|polygons| Ahead {
            key,
            rect,
            plan,
            polygons,
        });
        self.polygon_builds.ahead = ahead.ok();
        self.polygon_builds.ahead.is_some()
    }

    /// The tile the last sync started, unless a change since took it over.
    pub(in crate::bake) fn land_tile(&mut self) -> Option<CellRect> {
        let ahead = self.polygon_builds.ahead.take()?;
        let (spans, meshes) = match ahead.polygons.join() {
            Ok(built) => built,
            Err(panic) => std::panic::resume_unwind(panic),
        };
        self.polygon_builds.waiting.remove(&ahead.key);
        self.land(ahead.plan, spans, meshes);
        Some(ahead.rect)
    }
}
