//! Detour's `dtNodePool`: one node per polygon a search reached, holding its cost, the polygon it
//! came from and the point it entered at. It grows with what the search reached, never with the
//! navmesh, so starting a search is O(1).

use std::collections::BTreeSet;

use glam::Vec3;

use super::poly::PolyRef;
use super::TileKey;
use rusty_core::collections::Map;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Node {
    pub g: f32,
    pub from: Option<PolyRef>,
    /// Where the search entered: on the portal (A\*'s bend-least point, the flood's nearest),
    /// the start, or a link's landing.
    pub pos: Vec3,
}

#[derive(Default)]
pub(crate) struct NodePool(Map<PolyRef, Node>);

impl NodePool {
    pub(crate) fn begin(&mut self) {
        self.0.clear();
    }

    pub(crate) fn get(&self, r: PolyRef) -> Option<Node> {
        self.0.get(&r).copied()
    }

    pub(crate) fn g(&self, r: PolyRef) -> f32 {
        self.0.get(&r).map_or(f32::INFINITY, |n| n.g)
    }

    pub(crate) fn set(&mut self, r: PolyRef, node: Node) {
        self.0.insert(r, node);
    }

    /// The tiles of every polygon reached: a change elsewhere leaves the search as it is.
    pub(crate) fn tiles(&self) -> BTreeSet<TileKey> {
        self.0.keys().map(|r| r.tile).collect()
    }

    /// The polygons from the start to `to`.
    pub(crate) fn corridor(&self, to: PolyRef) -> Vec<PolyRef> {
        let mut path = vec![to];
        let mut at = to;
        while let Some(prev) = self.get(at).and_then(|n| n.from) {
            if path.len() > self.0.len() {
                break; // a cycle cannot form, but a corrupt pool must not hang the tick
            }
            path.push(prev);
            at = prev;
        }
        path.reverse();
        path
    }
}

#[cfg(test)]
#[path = "pool_tests.rs"]
mod tests;
