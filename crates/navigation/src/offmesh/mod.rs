//! A link names its ends as `(cell, layer)`, not span ids: a rebake rewrites its tile's ids.

mod authored;
mod generate;
#[cfg(test)]
mod tests;

use glam::Vec3;

pub(super) use authored::{authored_keys, AuthoredKey};
pub(super) use generate::{sort_generated, LinkParams};
pub use rusty_components::{OffMeshLinkData, OffMeshLinkKind};

use super::{NavigationGraph, SpanRef};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LinkEnd {
    pub gx: i32,
    pub gz: i32,
    pub layer: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OffMeshLink {
    pub kind: OffMeshLinkKind,
    pub start: Vec3,
    pub end: Vec3,
    pub from: LinkEnd,
    pub to: LinkEnd,
    pub bidirectional: bool,
    /// The cost of crossing, in world units; negative uses length times area cost.
    pub cost_override: f32,
    /// The link's navigation area: an agent whose mask excludes it never crosses it.
    pub area: u8,
    pub owner: Option<u32>,
}

impl OffMeshLink {
    pub fn data(&self, forward: bool) -> OffMeshLinkData {
        let (start, end) = if forward {
            (self.start, self.end)
        } else {
            (self.end, self.start)
        };
        OffMeshLinkData {
            kind: self.kind,
            start,
            end,
            owner: self.owner,
        }
    }
}

#[derive(Default)]
pub(super) struct OffMeshLinks {
    pub auto: Vec<OffMeshLink>,
    pub authored: Vec<OffMeshLink>,
}

impl OffMeshLinks {
    pub(crate) fn shift_origin(&mut self, by: Vec3) {
        for l in self.auto.iter_mut().chain(&mut self.authored) {
            (l.start, l.end) = (l.start + by, l.end + by);
        }
    }

    pub(crate) fn get(&self, id: u32) -> &OffMeshLink {
        let id = id as usize;
        match id.checked_sub(self.auto.len()) {
            Some(i) => &self.authored[i],
            None => &self.auto[id],
        }
    }
}

impl NavigationGraph {
    pub fn offmesh_links(&self) -> impl Iterator<Item = &OffMeshLink> {
        self.offmesh.auto.iter().chain(&self.offmesh.authored)
    }

    pub(super) fn link_end(&self, s: SpanRef) -> LinkEnd {
        let start = self.span_range(s.gx, s.gz).start as u32;
        LinkEnd {
            gx: s.gx,
            gz: s.gz,
            layer: s.index - start,
        }
    }

    /// The links land on polygons anew (`poly::links`). A link added, moved, edited or removed
    /// logs the tiles of both its ends' polygons, as a polygon change does: the island map and a
    /// held search that reached them see it. The "before" side is what the last indexing read,
    /// so callers may replace the link lists first.
    pub(super) fn index_links(&mut self) {
        let before = self.link_ways().clone();
        self.index_poly_links();
        let after = self.link_ways();
        let tiles: std::collections::BTreeSet<_> = before
            .symmetric_difference(after)
            .flat_map(|w| [w.0.tile, w.1.tile])
            .collect();
        if !tiles.is_empty() {
            self.links_changed(tiles.into_iter().collect());
        }
    }
}
