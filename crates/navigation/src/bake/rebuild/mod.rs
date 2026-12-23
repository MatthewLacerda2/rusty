//! A change rebuilds only the tiles it touches, from the bake's inputs. No tile cache (Detour's):
//! the raster is the smaller part, and the spans would have to be kept.

mod ahead;
mod hand;
mod sources;

pub(crate) use ahead::Ahead;

use std::collections::{BTreeMap, BTreeSet};

use super::region::{merge_overlapping, CellRect};
use crate::offmesh::{sort_generated, LinkEnd, LinkParams, OffMeshLink};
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

struct Plan {
    keys: BTreeSet<TileKey>,
    links: Option<(LinkParams, Vec<CellRect>)>,
}

impl Plan {
    /// The cells its links read.
    fn link_reads(&self) -> impl Iterator<Item = CellRect> + '_ {
        let grown = |(p, regions): &'_ (LinkParams, Vec<CellRect>)| {
            let halo = p.halo();
            regions.iter().map(move |r| r.grown(halo)).collect()
        };
        self.links.as_ref().map_or(Vec::new(), grown).into_iter()
    }
}

struct Built {
    meshes: BTreeMap<TileKey, Option<TilePolyMesh>>,
    links: Option<Vec<OffMeshLink>>,
    cells: usize,
}

impl NavigationGraph {
    /// `changed`: the cells whose eroded spans may differ.
    pub(crate) fn rebuild_over(&mut self, scene: &Scene, changed: &[CellRect], lap: Lap) {
        let Some(plan) = self.plan(scene, changed) else {
            return;
        };
        let taken = self.polygon_builds.supersede(&plan.keys);
        let sources = self.sources(scene, &plan);
        let built = sources.build(&plan.keys, plan.links.clone(), lap);
        self.land(built, plan);
        let taken: Vec<CellRect> = taken.iter().filter_map(|&k| self.tiles.rect(k)).collect();
        if !taken.is_empty() {
            self.log_rebaked(taken);
        }
        lap(Phase::Sync);
    }

    /// Whole tiles whose waiting change is now in the polygons.
    pub(in crate::bake) fn log_rebaked(&mut self, rects: Vec<CellRect>) {
        self.bake_generation = self.bake_generation.wrapping_add(1);
        if let Some(st) = self.bake_state.as_mut() {
            st.log.record(self.bake_generation, Some(rects));
        }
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
        let links = params.map(|p| {
            let grown = changed.iter().map(|&r| p.region(r, self.tiles.origin));
            let regions = merge_overlapping(grown.filter_map(|r| r.clamped(self)).collect());
            (p, regions)
        });
        Some(Plan { keys, links })
    }

    fn land(&mut self, built: Built, plan: Plan) {
        self.polygon_builds.rebuilt = crate::Rebuilt {
            tiles: built.meshes.len(),
            cells_rasterised: built.cells,
        };
        self.install_meshes(built.meshes);
        if let (Some(made), Some((_, regions))) = (built.links, plan.links) {
            let inside = |e: LinkEnd| regions.iter().any(|r| r.contains(e.gx, e.gz));
            let links = &mut self.offmesh.auto;
            links.retain(|l| !inside(l.from));
            links.extend(made);
            sort_generated(links);
        }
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

    /// The whole grid's, made anew; a graph written by hand gives its own.
    pub fn baked_spans(&self, scene: &Scene) -> SpanGrid {
        match &self.hand {
            Some(hand) => (**hand).clone(),
            None => {
                let all = self.sources_over(scene, vec![CellRect::all(self)]);
                all.scratch(&mut |_| {}).eroded
            }
        }
    }
}
