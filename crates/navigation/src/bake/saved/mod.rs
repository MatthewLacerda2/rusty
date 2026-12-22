//! A refused file changes nothing; else tiles whose fingerprint matches are installed and the rest
//! rebuilt from the colliders, with the tiles their erosion reaches (normally the neighbours).
//! Authored links are re-snapped, not saved.
//!
//! stored-format: the `<scene>.navmesh` bytes and their fingerprint

mod bytes;
mod file;
mod fingerprint;
mod links;
mod polys;
#[cfg(test)]
mod tests;

use super::super::{LinkEnd, NavigationGraph, OffMeshLink, TileKey};
use super::region::CellRect;
use super::BakeState;
use crate::offmesh::sort_generated;
use file::{Saved, SavedTile, Shape};
use rusty_scene::Scene;

pub fn baked_fingerprint(bytes: &[u8]) -> Option<u64> {
    file::decode(bytes).ok().map(|saved| saved.fingerprint)
}

/// A test hook: the offset of a saved navmesh's first polygon vertex height.
#[doc(hidden)]
pub fn first_saved_height(bytes: &[u8]) -> Option<usize> {
    file::first_vertex_height(bytes)
}

impl NavigationGraph {
    pub fn bake_to_bytes(&mut self, scene: &Scene) -> Vec<u8> {
        self.bake(scene);
        let (_, prints) = fingerprint::read(scene, self);
        let side = self.tiles.side;
        let origin = self.tiles.origin;
        let tiles = prints.tiles.iter().map(|(&key, &fingerprint)| {
            let home = |e: LinkEnd| (e.gx + origin.0, e.gz + origin.1);
            let leaving = |l: &&OffMeshLink| {
                let (x, z) = home(l.from);
                (x.div_euclid(side), z.div_euclid(side)) == key
            };
            let links = self.offmesh.auto.iter().filter(leaving);
            SavedTile {
                key,
                fingerprint,
                links: links.filter_map(|l| shifted(l, origin)).collect(),
                polys: self.polygons.get(&key).cloned().unwrap_or_default(),
            }
        });
        file::encode(&Saved {
            fingerprint: prints.whole,
            shape: self.shape(),
            tiles: tiles.collect(),
        })
    }

    /// What the polygons take in a saved file.
    pub fn polygon_file_bytes(&self) -> usize {
        let mut out = Vec::new();
        for m in self.polygons.values() {
            polys::encode(&mut out, m);
        }
        out.len()
    }

    /// Tiles rebaked.
    pub fn restore(&mut self, scene: &Scene, bytes: &[u8]) -> Result<usize, String> {
        let (restored, stale) = self.restored(scene, bytes)?;
        self.take_over(restored);
        Ok(stale)
    }

    /// `None` when only the live graph can say.
    pub fn restored_ahead(scene: &Scene, bytes: &[u8]) -> Option<Self> {
        let spacing = scene.nav_settings.grid_spacing;
        if !(spacing.is_finite() && spacing > 0.0) {
            return None;
        }
        let blank = Self::empty(0.0, 1.0, 0.0, 1.0, spacing, 1);
        blank.restored(scene, bytes).ok().map(|(graph, _)| graph)
    }

    fn restored(&self, scene: &Scene, bytes: &[u8]) -> Result<(Self, usize), String> {
        let saved = file::decode(bytes)?;
        let (b, spacing, side) = self.target_shape(scene);
        let mut g = Self::empty(b.min_x, b.max_x, b.min_z, b.max_z, spacing, side);
        if (saved.shape.spacing, saved.shape.side) != (spacing, side as u32) {
            return Err("baked on another grid".into());
        }
        g.adopt_settings(&scene.nav_settings);
        let (inputs, prints) = fingerprint::read(scene, &g);
        let (stale, mut links) = g.install_current(&saved, &prints.tiles)?;
        if stale.len() == prints.tiles.len() && !stale.is_empty() {
            return Err("the scene changed since the bake".into());
        }
        sort_generated(&mut links);
        g.offmesh.auto = links;
        g.bake_state = Some(Box::new(BakeState {
            inputs,
            log: Default::default(),
        }));
        let rects: Vec<CellRect> = stale.iter().filter_map(|&k| g.tiles.rect(k)).collect();
        let changed = g.eroded_change(scene, rects);
        g.rebuild_over(scene, &changed, &mut |_| {});
        let state = g.bake_state.take().expect("set above");
        g.offmesh.authored = g.resolve_authored(&state.inputs.link_keys());
        g.bake_state = Some(state);
        g.index_links();
        Ok((g, stale.len()))
    }

    pub(super) fn take_over(&mut self, mut g: Self) {
        let mut state = *g.bake_state.take().expect("a restored graph has its state");
        state.log = self.bake_state.take().map(|s| s.log).unwrap_or_default();
        g.bake_generation = self.bake_generation.wrapping_add(1);
        g.static_watch = self.static_watch.take();
        g.tracked_scene = self.tracked_scene.clone();
        g.requests = std::mem::take(&mut self.requests);
        state.log.record(g.bake_generation, None);
        g.bake_state = Some(Box::new(state));
        *self = g;
    }

    /// The saved tiles whose fingerprint matches, installed; the keys of the rest, and the
    /// installed tiles' links.
    fn install_current(
        &mut self,
        saved: &Saved,
        prints: &std::collections::BTreeMap<TileKey, u64>,
    ) -> Result<(Vec<TileKey>, Vec<OffMeshLink>), String> {
        let mut stale = Vec::new();
        let mut kept = saved.tiles.iter().peekable();
        let mut links = Vec::new();
        for (&key, &print) in prints {
            while kept.next_if(|t| t.key < key).is_some() {}
            match kept.next_if(|t| t.key == key && t.fingerprint == print) {
                Some(t) => {
                    self.tiles.rect(key).ok_or("a tile outside the bounds")?;
                    if !t.polys.polys.is_empty() {
                        self.polygons.insert(key, t.polys.clone());
                    }
                    let back = (-self.tiles.origin.0, -self.tiles.origin.1);
                    for l in &t.links {
                        links.push(shifted(l, back).ok_or("a link out of range")?);
                    }
                }
                None => stale.push(key),
            }
        }
        Ok((stale, links))
    }

    fn shape(&self) -> Shape {
        Shape {
            bounds: [self.min_x, self.max_x, self.min_z, self.max_z],
            spacing: self.grid_spacing,
            side: self.tiles.side as u32,
        }
    }
}

/// `None` when an end leaves the `i32` lattice: a malformed file, refused, never a panic.
fn shifted(l: &OffMeshLink, by: (i32, i32)) -> Option<OffMeshLink> {
    let mut l = l.clone();
    for e in [&mut l.from, &mut l.to] {
        (e.gx, e.gz) = (e.gx.checked_add(by.0)?, e.gz.checked_add(by.1)?);
    }
    Some(l)
}
