//! A change rebuilds only the tiles it touches, from the bake's inputs. No tile cache (Detour's):
//! the raster is the smaller part, and the spans would have to be kept.

mod ahead;
mod hand;

pub(crate) use ahead::Ahead;

use std::collections::{BTreeMap, BTreeSet};

use super::erosion;
use super::region::{merge_overlapping, CellRect};
use crate::offmesh::{sort_generated, LinkEnd, LinkParams};
use crate::{NavigationGraph, SpanGrid, TileKey, TilePolyMesh};
use rusty_scene::Scene;

/// A rebuild's parts, in order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Phase {
    Raster,
    Carve,
    Erosion,
    Polygons,
    /// The tile swapped in, links landed.
    Sync,
}

/// Told each part as it ends: the sim reads no clock.
pub(crate) type Lap<'a> = &'a mut dyn FnMut(Phase);

type Meshes = BTreeMap<TileKey, Option<TilePolyMesh>>;

struct Plan {
    keys: BTreeSet<TileKey>,
    params: Option<LinkParams>,
    links: Vec<CellRect>,
}

struct Scratch {
    raw: SpanGrid,
    eroded: SpanGrid,
    cells: usize,
}

impl NavigationGraph {
    /// `changed`: the cells whose eroded spans may differ.
    pub(crate) fn rebuild_over(&mut self, scene: &Scene, changed: &[CellRect], lap: Lap) {
        let Some(plan) = self.plan(scene, changed) else {
            return;
        };
        self.polygon_builds.supersede(&plan.keys);
        let spans = self.scratch_for(scene, &plan, lap);
        let meshes = spans.eroded.tile_meshes(&plan.keys);
        lap(Phase::Polygons);
        self.land(plan, spans, meshes);
        lap(Phase::Sync);
    }

    fn plan(&self, scene: &Scene, changed: &[CellRect]) -> Option<Plan> {
        let changed: Vec<CellRect> = changed.iter().filter_map(|r| r.clamped(self)).collect();
        if changed.is_empty() || self.bake_state.is_none() {
            return None;
        }
        let mut keys = BTreeSet::new();
        for &r in &changed {
            keys.extend(self.tiles.keys_over(self.polygon_rect(r)));
        }
        let params = LinkParams::new(&scene.nav_settings, self.grid_spacing);
        let links: Vec<CellRect> = match &params {
            Some(p) => {
                let grown = changed.iter().map(|&r| p.region(r, self.tiles.origin));
                merge_overlapping(grown.filter_map(|r| r.clamped(self)).collect())
            }
            None => Vec::new(),
        };
        Some(Plan {
            keys,
            params,
            links,
        })
    }

    fn land(&mut self, plan: Plan, spans: Scratch, meshes: Meshes) {
        self.polygon_builds.rebuilt = crate::Rebuilt {
            tiles: meshes.len(),
            cells_rasterised: spans.cells,
        };
        self.install_meshes(meshes);
        if let Some(p) = plan.params {
            self.regenerate_links(&spans, &p, &plan.links);
        }
        drop(spans);
        let authored = self.bake_state.as_ref().map(|st| st.inputs.link_keys());
        self.offmesh.authored = self.resolve_authored(&authored.unwrap_or_default());
        self.index_links();
    }

    /// A bench hook: one tile rebuilt, as a door in it does.
    #[doc(hidden)]
    pub fn rebuild_tile(&mut self, scene: &Scene, key: TileKey, lap: Lap) {
        if let Some(r) = self.tiles.rect(key) {
            self.rebuild_over(scene, &[r], lap);
        }
    }

    /// Over the plan's tiles and what a link of its own reads, a cell wider.
    fn scratch_for(&self, scene: &Scene, plan: &Plan, lap: Lap) -> Scratch {
        let halo = plan.params.as_ref().map_or(0, LinkParams::halo);
        let tiles = plan.keys.iter().map(|&k| self.tiles.span(k).grown(1));
        let near = plan.links.iter().map(|r| r.grown(halo));
        let eroded = merge_overlapping(tiles.chain(near).filter_map(|r| r.clamped(self)).collect());
        self.scratch(scene, &eroded, lap)
    }

    fn scratch(&self, scene: &Scene, eroded: &[CellRect], lap: Lap) -> Scratch {
        let radius = scene.nav_settings.agent_radius;
        let reach = erosion::reach(radius, self.grid_spacing);
        let grown = eroded.iter().filter_map(|r| r.grown(reach).clamped(self));
        let rasterised = merge_overlapping(grown.collect());
        let mut raw = SpanGrid::like(self);
        if let Some(st) = self.bake_state.as_ref() {
            for &r in &rasterised {
                let ids = st.inputs.collider_ids_in(r);
                let volumes = st.inputs.obstacles_in(r);
                let boxes = st.inputs.modifiers_in(r);
                raw.rebuild_raw(scene, &ids, (&volumes, &boxes), r, lap);
            }
        }
        let mut out = SpanGrid::like(self);
        for &r in eroded {
            out.splice(r, &raw.eroded_columns(radius, r));
        }
        lap(Phase::Erosion);
        Scratch {
            raw,
            eroded: out,
            cells: rasterised.iter().map(|r| r.cells()).sum(),
        }
    }

    /// The whole grid's, made anew; a graph written by hand gives its own.
    pub fn baked_spans(&self, scene: &Scene) -> SpanGrid {
        match &self.hand {
            Some(hand) => (**hand).clone(),
            None => {
                self.scratch(scene, &[CellRect::all(self)], &mut |_| {})
                    .eroded
            }
        }
    }

    fn regenerate_links(&mut self, spans: &Scratch, p: &LinkParams, regions: &[CellRect]) {
        let inside = |e: LinkEnd| regions.iter().any(|r| r.contains(e.gx, e.gz));
        let mut links = std::mem::take(&mut self.offmesh.auto);
        links.retain(|l| !inside(l.from));
        for &r in regions {
            links.extend(spans.eroded.generate_links(&spans.raw, p, r));
        }
        sort_generated(&mut links);
        self.offmesh.auto = links;
    }
}
