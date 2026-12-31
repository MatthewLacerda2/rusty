//! The whole grid's spans, tile by tile on every core: in one piece, a kilometre of cells
//! holds every collider's cuts at once.

use super::super::modifiers::ModifierVolume;
use super::super::raster::Solids;
use super::super::CellRect;
use crate::obstacle::ObstacleVolume;
use crate::{cores, NavigationGraph, SpanGrid};
use rusty_core::collections::Map;
use rusty_scene::Scene;

/// Tiles made at once, before they are written in.
const AT_ONCE: usize = 64;

impl NavigationGraph {
    /// What a rebuild of every tile at once makes.
    pub(super) fn spans_by_tile(&self, scene: &Scene) -> SpanGrid {
        let blank = SpanGrid::like(self);
        let Some(inputs) = self.bake_state.as_ref().map(|st| &st.inputs) else {
            return blank;
        };
        let all = CellRect::all(self);
        let tiles: Vec<CellRect> = (blank.tiles.keys_over(all))
            .filter_map(|key| blank.tiles.rect(key)?.intersection(all))
            .collect();
        let radius = scene.nav_settings.agent_radius;
        let mut solids: Map<u32, Option<Solids>> = Map::default();
        let mut raw = blank.clone();
        for some in tiles.chunks(AT_ONCE) {
            let ids: Vec<Vec<u32>> = (some.iter())
                .map(|&tile| inputs.collider_ids_in(tile))
                .collect();
            for &id in ids.iter().flatten() {
                solids.entry(id).or_insert_with(|| Solids::of(scene, id));
            }
            let work: Vec<_> = (some.iter().zip(&ids))
                .map(|(&tile, ids)| {
                    let obstacles: Vec<&ObstacleVolume> = inputs.obstacles_in(tile);
                    let modifiers: Vec<&ModifierVolume> = inputs.modifiers_in(tile);
                    (tile, ids, obstacles, modifiers)
                })
                .collect();
            let made = cores::map(&work, |(tile, ids, obstacles, modifiers)| {
                let solids = ids.iter().filter_map(|id| solids.get(id)?.as_ref());
                raw.raw_columns(solids, (obstacles, modifiers), *tile, &mut |_| {})
            });
            for (&tile, cols) in some.iter().zip(made) {
                raw.splice(tile, &cols);
            }
        }
        // Every tile is in before any erodes: erosion reads its neighbours.
        drop(solids);
        let mut eroded = blank;
        for some in tiles.chunks(AT_ONCE) {
            let made = cores::map(some, |&tile| raw.eroded_columns(radius, tile));
            for (&tile, cols) in some.iter().zip(made) {
                eroded.splice(tile, &cols);
            }
        }
        eroded
    }
}

#[cfg(test)]
#[path = "whole_tests.rs"]
mod tests;
