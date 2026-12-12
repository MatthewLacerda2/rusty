//! A tile rebuild without Detour's tile cache: the spans are rasterised from the bake's inputs and
//! dropped once the polygons exist. A tile stitches to its neighbours' outlines (`seams`), so a
//! change rebuilds the tiles it touches and their ring, from the spans of a ring more.

mod hand;

use std::collections::BTreeSet;

use super::erosion;
use super::region::{merge_overlapping, CellRect};
use crate::offmesh::{sort_generated, LinkEnd, LinkParams};
use crate::{NavigationGraph, SpanGrid, TileKey};
use rusty_scene::Scene;

/// −x, +z, +x, −z.
const AROUND: [(i32, i32); 4] = [(-1, 0), (0, 1), (1, 0), (0, -1)];

struct Scratch {
    raw: SpanGrid,
    eroded: SpanGrid,
}

impl NavigationGraph {
    /// `changed`: the cells whose eroded spans may differ.
    pub(crate) fn rebuild_over(&mut self, scene: &Scene, changed: &[CellRect]) {
        let changed: Vec<CellRect> = changed.iter().filter_map(|r| r.clamped(self)).collect();
        if changed.is_empty() || self.bake_state.is_none() {
            return;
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
        let halo = params.as_ref().map_or(0, LinkParams::halo);
        let spans = self.scratch_for(scene, &keys, (&links, halo));
        self.install_meshes(spans.eroded.tile_meshes(&keys));
        if let Some(p) = params {
            self.regenerate_links(&spans, &p, &links);
        }
        drop(spans);
        let authored = self.bake_state.as_ref().map(|st| st.inputs.link_keys());
        self.offmesh.authored = self.resolve_authored(&authored.unwrap_or_default());
        self.index_links();
    }

    /// A bench hook: one tile rebuilt, as a door opening in it rebuilds it.
    #[doc(hidden)]
    pub fn rebuild_tile(&mut self, scene: &Scene, key: TileKey) {
        if let Some(r) = self.tiles.rect(key) {
            self.rebuild_over(scene, &[r]);
        }
    }

    /// Over `keys`, their ring and what a link from `links` reads, a cell wider.
    fn scratch_for(
        &self,
        scene: &Scene,
        keys: &BTreeSet<TileKey>,
        (links, halo): (&[CellRect], i32),
    ) -> Scratch {
        let mut outlined = keys.clone();
        for &(x, z) in keys {
            outlined.extend(AROUND.iter().map(|&(dx, dz)| (x + dx, z + dz)));
        }
        let tiles = outlined.iter().map(|&k| self.tiles.span(k).grown(1));
        let near = links.iter().map(|r| r.grown(halo));
        let eroded = merge_overlapping(tiles.chain(near).filter_map(|r| r.clamped(self)).collect());
        self.scratch(scene, &eroded)
    }

    fn scratch(&self, scene: &Scene, eroded: &[CellRect]) -> Scratch {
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
                raw.rebuild_raw(scene, &ids, (&volumes, &boxes), r);
            }
        }
        let mut out = SpanGrid::like(self);
        for &r in eroded {
            out.splice(r, &raw.eroded_columns(radius, r));
        }
        Scratch { raw, eroded: out }
    }

    /// The whole grid's, made anew; a graph written by hand gives its own.
    pub fn baked_spans(&self, scene: &Scene) -> SpanGrid {
        match &self.hand {
            Some(hand) => (**hand).clone(),
            None => self.scratch(scene, &[CellRect::all(self)]).eroded,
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
