//! No solid, no span: there is no implicit ground past the geometry. Rasterising, merging,
//! carving and modifiers are per column and erosion reads a fixed neighbourhood, so a rebuild of
//! some tiles gives a full bake's result. A bake keeps its inputs and the polygons, no span.
//! Deterministic: pure geometry, a total order on every sort, no RNG or clock.

mod carve;
mod columns;
mod erosion;
mod heightfield;
mod inputs;
mod modifiers;
mod plane;
mod raster;
mod rebuild;
mod region;
mod saved;
mod state;
mod still;
mod sync;

#[cfg(test)]
mod tests;

pub(crate) use columns::Columns;
pub(crate) use rebuild::Ahead;
pub use rebuild::Phase;
pub(crate) use region::merge_overlapping;
pub use region::{CellFrame, CellGrid, CellRect};
pub use saved::{baked_fingerprint, first_saved_height};
pub use state::BakeState;
pub use still::Start;
pub(super) use still::StaticWatch;
pub(crate) use sync::Pieces;
pub use sync::Rebake;

use super::obstacle::ObstacleVolume;
use super::offmesh::{authored_keys, AuthoredKey, LinkParams};
use super::{NavigationGraph, SpanGrid};
use crate::grid::TileKey;
use inputs::{collider_keys, obstacle_keys, sources, BakeInputs, Source};
use modifiers::{modifier_keys, ModifierVolume};
use rusty_physics::collider_world_triangles;
use rusty_scene::Scene;
use std::collections::BTreeMap;

impl NavigationGraph {
    /// Each tile rasterised on its own, then eroded reading its neighbours', so no border shows.
    pub fn bake(&mut self, scene: &Scene) {
        let log = self.bake_state.take().map(|s| s.log).unwrap_or_default();
        self.reshape_for(scene);
        self.clear_polygons();
        let settings = &scene.nav_settings;
        self.adopt_settings(settings);
        self.bake_generation = self.bake_generation.wrapping_add(1);

        let colliders = collider_keys(scene);
        let obstacles = obstacle_keys(scene);
        let modifiers = modifier_keys(scene);
        let volumes: Vec<&ObstacleVolume> = obstacles.iter().map(|(_, v)| v).collect();
        let boxes: Vec<&ModifierVolume> = modifiers.iter().map(|(_, v)| v).collect();
        let ids: Vec<u32> = colliders.iter().map(|&(id, _)| id).collect();
        let (raw, rects) = self.raw_by_tile(scene, &ids, (&volumes, &boxes));
        let mut eroded = SpanGrid::like(self);
        for key in raw.tile_keys() {
            if let Some(tile) = raw.tiles.rect(key) {
                eroded.splice(tile, &raw.eroded_columns(settings.agent_radius, tile));
            }
        }
        let keys = eroded.tile_keys().into_iter().collect();
        self.install_meshes(eroded.tile_meshes(&keys));
        self.offmesh.auto = match LinkParams::new(settings, self.grid_spacing) {
            Some(p) => eroded.generate_links(&raw, &p, CellRect::all(self)),
            None => Vec::new(),
        };
        drop((raw, eroded));
        let links = authored_keys(scene);
        self.offmesh.authored = self.resolve_authored(&links);
        self.index_links();

        let colliders = colliders.into_iter().zip(rects);
        let colliders = colliders.map(|((id, key), rect)| Source { id, key, rect });
        let keys = (obstacles, modifiers, links);
        let inputs = record_inputs(self, settings, colliders.collect(), keys);
        let mut state = BakeState { inputs, log };
        state.log.record(self.bake_generation, None);
        self.bake_state = Some(Box::new(state));
    }

    /// And every collider's footprint.
    fn raw_by_tile(
        &self,
        scene: &Scene,
        ids: &[u32],
        volumes: (&[&ObstacleVolume], &[&ModifierVolume]),
    ) -> (SpanGrid, Vec<Option<CellRect>>) {
        let mut raw = SpanGrid::like(self);
        let rects: Vec<Option<CellRect>> = ids
            .iter()
            .map(|&id| collider_world_triangles(scene, id))
            .map(|mesh| mesh.and_then(|m| raster::footprint(&raw, &m.vertices)))
            .collect();
        let mut by_tile: BTreeMap<TileKey, Vec<u32>> = BTreeMap::new();
        for (&id, rect) in ids.iter().zip(&rects) {
            let Some(r) = rect.and_then(|r| r.clamped(&raw)) else {
                continue;
            };
            for key in raw.tiles.keys_over(r) {
                by_tile.entry(key).or_default().push(id);
            }
        }
        for (&key, ids) in &by_tile {
            if let Some(tile) = raw.tiles.rect(key) {
                let solids = ids.iter().filter_map(|&id| raster::Solids::of(scene, id));
                raw.rebuild_raw(solids, volumes, tile, &mut |_| {});
            }
        }
        (raw, rects)
    }

    pub(crate) fn clear_polygons(&mut self) {
        self.hand = None;
        self.polygons.clear();
        self.polygon_builds = Default::default();
        self.pieces = Default::default();
        self.polygons_changed(None);
    }

    fn adopt_settings(&mut self, settings: &super::NavMeshSettings) {
        self.max_step = settings.max_step;
        self.max_slope = settings.max_slope;
        self.agent_height = settings.agent_height.max(0.0);
        self.area_costs = super::cost_table(&settings.areas);
    }
}

impl SpanGrid {
    fn rebuild_raw(
        &mut self,
        solids: impl IntoIterator<Item = impl std::borrow::Borrow<raster::Solids>>,
        (obstacles, modifiers): (&[&ObstacleVolume], &[&ModifierVolume]),
        region: CellRect,
        lap: rebuild::Lap,
    ) {
        let cols = self.raw_columns(solids, (obstacles, modifiers), region, lap);
        self.splice(region, &cols);
        lap(Phase::Carve);
    }

    /// What [`SpanGrid::rebuild_raw`] writes over `region`.
    fn raw_columns(
        &self,
        solids: impl IntoIterator<Item = impl std::borrow::Borrow<raster::Solids>>,
        (obstacles, modifiers): (&[&ObstacleVolume], &[&ModifierVolume]),
        region: CellRect,
        lap: rebuild::Lap,
    ) -> Columns {
        let solids = raster::rasterize(self, solids, region);
        let mut cols = self.build_columns(&solids, region);
        lap(Phase::Raster);
        carve::carve(self, &mut cols, region, obstacles);
        modifiers::apply(self, &mut cols, region, modifiers);
        cols
    }
}

fn record_inputs(
    g: &NavigationGraph,
    settings: &super::NavMeshSettings,
    colliders: Vec<Source<inputs::ColliderKey>>,
    (obstacles, modifiers, links): InputKeys,
) -> BakeInputs {
    BakeInputs {
        settings: settings.clone(),
        colliders,
        obstacles: sources(obstacles, |v| raster::footprint(g, &v.triangles().concat())),
        modifiers: sources(modifiers, |v| v.footprint(g)),
        links: sources(links, |k| link_rect(g, k)),
    }
}

type InputKeys = (
    Vec<(u32, ObstacleVolume)>,
    Vec<(u32, ModifierVolume)>,
    Vec<(u32, AuthoredKey)>,
);

fn link_rect(g: &NavigationGraph, k: &AuthoredKey) -> Option<CellRect> {
    CellRect::covering(g, k.start.min(k.end), k.start.max(k.end))
}
