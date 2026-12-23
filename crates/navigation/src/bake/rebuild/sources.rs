//! What a rebuild reads of the scene, taken on the tick; the spans, polygons and links are made
//! from it alone, on any thread.

use std::collections::BTreeSet;

use super::{Built, Lap, Phase, Plan};
use crate::bake::modifiers::ModifierVolume;
use crate::bake::raster::Solids;
use crate::bake::{erosion, merge_overlapping, CellRect};
use crate::obstacle::ObstacleVolume;
use crate::offmesh::LinkParams;
use crate::{NavigationGraph, SpanGrid, TileKey};
use rusty_scene::Scene;

pub(super) struct Sources {
    /// No span, on the graph's frame.
    blank: SpanGrid,
    radius: f32,
    eroded: Vec<CellRect>,
    regions: Vec<Region>,
}

struct Region {
    rect: CellRect,
    solids: Vec<Solids>,
    obstacles: Vec<ObstacleVolume>,
    modifiers: Vec<ModifierVolume>,
}

pub(super) struct Scratch {
    pub raw: SpanGrid,
    pub eroded: SpanGrid,
}

impl Sources {
    pub fn cells(&self) -> usize {
        self.regions.iter().map(|r| r.rect.cells()).sum()
    }

    pub fn scratch(self, lap: Lap) -> Scratch {
        let mut raw = self.blank.clone();
        for r in &self.regions {
            let obstacles: Vec<_> = r.obstacles.iter().collect();
            let modifiers: Vec<_> = r.modifiers.iter().collect();
            raw.rebuild_raw(&r.solids, (&obstacles, &modifiers), r.rect, lap);
        }
        let mut eroded = self.blank;
        for &r in &self.eroded {
            eroded.splice(r, &raw.eroded_columns(self.radius, r));
        }
        lap(Phase::Erosion);
        Scratch { raw, eroded }
    }

    pub fn build(
        self,
        keys: &BTreeSet<TileKey>,
        links: Option<(LinkParams, Vec<CellRect>)>,
        lap: Lap,
    ) -> Built {
        let cells = self.cells();
        let spans = self.scratch(lap);
        let meshes = spans.eroded.tile_meshes(keys);
        lap(Phase::Polygons);
        let links = links.map(|(p, regions)| {
            let made = regions
                .iter()
                .flat_map(|&r| spans.eroded.generate_links(&spans.raw, &p, r));
            made.collect()
        });
        Built {
            meshes,
            links,
            cells,
        }
    }
}

impl NavigationGraph {
    /// Over the plan's tiles and what a link of its own reads, a cell wider.
    pub(super) fn sources(&self, scene: &Scene, plan: &Plan) -> Sources {
        let tiles = plan.keys.iter().map(|&k| self.tiles.span(k).grown(1));
        let rects = tiles.chain(plan.link_reads());
        let eroded = merge_overlapping(rects.filter_map(|r| r.clamped(self)).collect());
        self.sources_over(scene, eroded)
    }

    pub(super) fn sources_over(&self, scene: &Scene, eroded: Vec<CellRect>) -> Sources {
        let radius = scene.nav_settings.agent_radius;
        let reach = erosion::reach(radius, self.grid_spacing);
        let grown = eroded.iter().filter_map(|r| r.grown(reach).clamped(self));
        let rasterised = merge_overlapping(grown.collect());
        let inputs = self.bake_state.as_ref().map(|st| &st.inputs);
        let regions = inputs.into_iter().flat_map(|inputs| {
            rasterised.iter().map(|&rect| {
                let ids = inputs.collider_ids_in(rect).into_iter();
                Region {
                    rect,
                    solids: ids.filter_map(|id| Solids::of(scene, id)).collect(),
                    obstacles: inputs.obstacles_in(rect).into_iter().cloned().collect(),
                    modifiers: inputs.modifiers_in(rect).into_iter().cloned().collect(),
                }
            })
        });
        Sources {
            blank: SpanGrid::like(self),
            radius,
            regions: regions.collect(),
            eroded,
        }
    }
}
