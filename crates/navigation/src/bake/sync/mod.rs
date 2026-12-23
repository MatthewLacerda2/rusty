//! A settings, spacing or tile-side change is a full bake; a bounds change keeps the tiles
//! (`grow.rs`).

mod grow;
mod pieces;

pub(crate) use pieces::Pieces;

use std::collections::BTreeSet;

use super::super::NavigationGraph;
use super::erosion;
use super::inputs::{diff, InputKeys};
use super::modifiers::ModifierVolume;
use super::raster;
use super::region::{merge_overlapping, CellRect};
use super::{link_rect, BakeState, ObstacleVolume};
use crate::offmesh::AuthoredKey;
use rusty_physics::collider_world_triangles;
use rusty_scene::Scene;

#[cfg(test)]
thread_local! {
    pub(crate) static STATIC_DIFFS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[derive(Clone, Debug, PartialEq)]
pub enum Rebake {
    Unchanged,
    Incremental(Vec<CellRect>),
    Full,
}

impl Rebake {
    pub(super) fn and(self, built: Option<CellRect>) -> Self {
        match (self, built) {
            (Self::Unchanged, Some(rect)) => Self::Incremental(vec![rect]),
            (Self::Incremental(mut rects), Some(rect)) => {
                rects.push(rect);
                Self::Incremental(rects)
            }
            (rebake, _) => rebake,
        }
    }
}

impl NavigationGraph {
    /// Area costs are not a bake input: a changed cost only makes cached agent paths stale. The
    /// rebuild waits for a sync that changes nothing: a drag rebuilds once, when it stops.
    pub fn sync(&mut self, scene: &Scene) -> Rebake {
        let rebake = self.sync_inner(scene, false);
        if rebake == Rebake::Unchanged {
            self.build_deferred_polygons(scene);
        }
        rebake
    }

    pub fn is_current_for(&self, scene: &Scene) -> bool {
        self.polygon_builds.waiting.is_empty()
            && self.bakes_current(scene, false)
            && (self.bake_state.as_ref())
                .is_some_and(|st| st.inputs.are(InputKeys::of(scene, false)))
    }

    fn bakes_current(&self, scene: &Scene, statics_still: bool) -> bool {
        self.bake_state.as_ref().is_some_and(|st| {
            st.inputs.settings.bakes_like(&scene.nav_settings)
                && (statics_still || !self.needs_reshape(scene))
        })
    }

    pub(super) fn sync_inner(&mut self, scene: &Scene, statics_still: bool) -> Rebake {
        let regrow = !statics_still && self.can_regrow(scene);
        let current = regrow || self.bakes_current(scene, statics_still);
        if current {
            self.set_area_costs(&scene.nav_settings.areas);
        }
        let Some(mut st) = self.bake_state.take().filter(|_| current) else {
            self.bake(scene);
            return Rebake::Full;
        };
        let pieces = self.pieces.moved(scene);
        let edges = match regrow {
            true => self.regrow(scene, &mut st),
            false => Vec::new(),
        };
        let keys = InputKeys::of(scene, statics_still);
        let (dirty, mut late, link_dirty) = st.update_inputs(scene, keys, &pieces, self);
        // An input wholly past the bounds dirties nothing; a later regrow rebakes its tiles.
        let on_grid = |rs: Vec<CellRect>| -> Vec<CellRect> {
            rs.into_iter().filter_map(|r| r.clamped(self)).collect()
        };
        let (mut dirty, link_dirty) = (on_grid(dirty), on_grid(link_dirty));
        // Bounds that grow or shrink with a piece leave its edges to it.
        match pieces.is_empty() {
            true => dirty.extend(edges),
            false => late.extend(edges),
        }
        self.wait_for(scene, &late);
        if !regrow && dirty.is_empty() && link_dirty.is_empty() {
            self.bake_state = Some(st);
            return Rebake::Unchanged;
        }
        let mut changed = self.eroded_change(scene, dirty);
        self.polygon_builds.defer(&changed);
        if !link_dirty.is_empty() {
            self.offmesh.authored = self.resolve_authored(&st.inputs.link_keys());
            self.index_links();
        }
        changed.extend(link_dirty);
        let changed = merge_overlapping(changed);
        self.bake_generation = self.bake_generation.wrapping_add(1);
        let logged = (!regrow).then(|| changed.clone());
        st.log.record(self.bake_generation, logged);
        self.bake_state = Some(st);
        Rebake::Incremental(changed)
    }

    /// The cells whose eroded spans a change over `dirty` can move.
    pub(super) fn eroded_change(&self, scene: &Scene, dirty: Vec<CellRect>) -> Vec<CellRect> {
        let regions =
            merge_overlapping(dirty.into_iter().filter_map(|r| r.clamped(self)).collect());
        let reach = erosion::reach(scene.nav_settings.agent_radius, self.grid_spacing);
        let grown = regions.iter().filter_map(|r| r.grown(reach).clamped(self));
        merge_overlapping(grown.collect())
    }
}

impl BakeState {
    fn update_inputs(
        &mut self,
        scene: &Scene,
        keys: InputKeys,
        pieces: &BTreeSet<u32>,
        g: &NavigationGraph,
    ) -> (Vec<CellRect>, Vec<CellRect>, Vec<CellRect>) {
        let InputKeys {
            colliders,
            obstacles,
            modifiers,
            links,
        } = keys;
        let (mut dirty, mut late) = (Vec::new(), Vec::new());
        let mut mark = |id: u32, rect: Option<CellRect>| match pieces.contains(&id) {
            true => late.extend(rect),
            false => dirty.extend(rect),
        };
        let raw = g;
        if let Some(colliders) = colliders {
            #[cfg(test)]
            STATIC_DIFFS.with(|n| n.set(n.get() + 1));
            let collider_rect = |id: u32, _: &_| {
                let mesh = collider_world_triangles(scene, id)?;
                raster::footprint(raw, &mesh.vertices)
            };
            self.inputs.colliders =
                diff(&self.inputs.colliders, colliders, collider_rect, &mut mark);
        }
        let obstacle_rect =
            |_: u32, v: &ObstacleVolume| raster::footprint(raw, &v.triangles().concat());
        let obstacles = diff(&self.inputs.obstacles, obstacles, obstacle_rect, &mut mark);
        let modifier_rect = |_: u32, v: &ModifierVolume| v.footprint(raw);
        let modifiers = diff(&self.inputs.modifiers, modifiers, modifier_rect, &mut mark);
        self.inputs.obstacles = obstacles;
        self.inputs.modifiers = modifiers;
        (dirty, late, self.update_links(links, g))
    }

    fn update_links(
        &mut self,
        links: Vec<(u32, AuthoredKey)>,
        g: &NavigationGraph,
    ) -> Vec<CellRect> {
        let mut dirty = Vec::new();
        let rect = |_: u32, k: &AuthoredKey| link_rect(g, k);
        self.inputs.links = diff(&self.inputs.links, links, rect, &mut |_, r| dirty.extend(r));
        dirty
    }
}
