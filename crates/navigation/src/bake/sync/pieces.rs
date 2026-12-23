//! A streamed piece's tiles wait their turn: what it brings or takes is rebuilt a tile a tick,
//! where any other change is rebuilt in its own.

use std::collections::{BTreeMap, BTreeSet};

use crate::bake::{erosion, CellRect};
use crate::{NavigationGraph, TileKey};
use rusty_scene::runtime::membership::Member;
use rusty_scene::streaming::Streaming;
use rusty_scene::Scene;

#[derive(Default)]
pub(crate) struct Pieces {
    /// By handle, at the last sync.
    here: BTreeSet<u32>,
    /// Their entities, each with its piece.
    of: BTreeMap<u32, u32>,
}

impl Pieces {
    /// The entities that came or went with their piece since the last call. One spawned into a
    /// piece, or destroyed out of it, is not among them.
    pub(super) fn moved(&mut self, scene: &Scene) -> BTreeSet<u32> {
        let here = Streaming::pieces(scene);
        if here == self.here {
            return BTreeSet::new();
        }
        let piece_of = |&id: &u32| match scene.member_of(id) {
            Some(Member::Scene(Some(h))) if here.contains(&h) => Some((id, h)),
            _ => None,
        };
        let of = scene.world.ids().iter().filter_map(piece_of).collect();
        let old = std::mem::replace(self, Self { here, of });
        let came = self.of.iter().filter(|(_, h)| !old.here.contains(h));
        let went = old.of.iter().filter(|(_, h)| !self.here.contains(h));
        came.chain(went).map(|(&id, _)| id).collect()
    }
}

impl NavigationGraph {
    /// Not merged: a union would take in tiles none touches.
    pub(super) fn wait_for(&mut self, scene: &Scene, late: &[CellRect]) {
        let reach = erosion::reach(scene.nav_settings.agent_radius, self.grid_spacing);
        let grown = late.iter().filter_map(|r| r.clamped(self));
        let grown = grown.filter_map(|r| r.grown(reach).clamped(self));
        let keys: BTreeSet<TileKey> = grown.flat_map(|r| self.tiles.keys_over(r)).collect();
        self.polygon_builds.supersede(&keys);
        self.polygon_builds.marked = !late.is_empty();
        self.polygon_builds.waiting.extend(keys);
    }

    /// The tile started at the last sync lands, and the next starts: the nearest to the
    /// streaming source, ties by key.
    pub(in crate::bake) fn build_waiting(&mut self, scene: &Scene) -> Option<CellRect> {
        let landed = self.land_tile();
        if let Some(rect) = landed {
            self.polygon_builds.built(vec![rect]);
            self.bake_generation = self.bake_generation.wrapping_add(1);
            if let Some(st) = self.bake_state.as_mut() {
                st.log.record(self.bake_generation, Some(vec![rect]));
            }
        }
        if std::mem::take(&mut self.polygon_builds.marked) {
            return landed;
        }
        let Some(next) = self.next_waiting(scene) else {
            return landed;
        };
        if !self.start_tile(scene, next) {
            let rect = self.tiles.rect(next);
            self.polygon_builds.defer(rect.as_slice());
            self.polygon_builds.waiting.remove(&next);
        }
        landed
    }

    fn next_waiting(&self, scene: &Scene) -> Option<TileKey> {
        let source = Streaming::source_position(scene).map(|at| self.world_cell(at));
        let away = |key: TileKey| {
            let (Some((x, z)), r) = (source, self.tiles.span(key)) else {
                return 0;
            };
            let off = |v: i32, lo: i32, hi: i32| i64::from((lo - v).max(v - hi).max(0));
            off(x, r.x0, r.x1).pow(2) + off(z, r.z0, r.z1).pow(2)
        };
        let waiting = self.polygon_builds.waiting.iter().copied();
        waiting.min_by_key(|&key| (away(key), key))
    }
}
