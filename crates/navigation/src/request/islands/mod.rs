//! A goal whose island the start's links never reach is unreachable for any mask, so its search is
//! capped at [`UNREACHABLE_SEARCH_NODES`]. A polygon change reads anew the tiles it touched and
//! their neighbours (`parts`); the islands are then joined from every tile's parts, a few a tile.

mod parts;

use std::cell::{RefCell, RefMut};
use std::collections::{BTreeMap, VecDeque};

use super::super::astar::MAX_SEARCH_NODES;
use super::super::poly::PolyRef;
use super::super::NavigationGraph;
use crate::TileKey;
use parts::Parts;

/// Room to walk the partial path well toward the goal.
pub const UNREACHABLE_SEARCH_NODES: u32 = 4_096;

pub(crate) struct IslandMap {
    epoch: u64,
    tiles: BTreeMap<TileKey, Parts>,
    /// By the island a link leaves.
    exits: Vec<Vec<u32>>,
}

impl IslandMap {
    /// Numbered by their lowest polygon.
    pub(crate) fn of(&self, r: PolyRef) -> Option<u32> {
        self.tiles.get(&r.tile)?.island_of(r.poly)
    }

    pub(crate) fn count(&self) -> usize {
        self.exits.len()
    }
}

#[derive(Default)]
pub(crate) struct Islands {
    map: RefCell<Option<IslandMap>>,
    #[cfg(test)]
    /// Every tile it read, over its life.
    pub(crate) read: std::cell::Cell<usize>,
}

impl Islands {
    pub(crate) fn heap_bytes(&self) -> usize {
        let map = self.map.borrow();
        map.as_ref().map_or(0, |m| {
            let entry = std::mem::size_of::<(TileKey, Parts)>();
            let tiles = m.tiles.values().map(|t| entry + t.heap_bytes());
            let exits = m.exits.iter().map(|e| e.capacity() * 4);
            tiles.sum::<usize>() + exits.sum::<usize>()
        })
    }
}

impl NavigationGraph {
    /// A bench hook: logged as changed, as by a door.
    #[doc(hidden)]
    pub fn touch_tile(&mut self, key: TileKey) {
        self.polygons_changed(Some(vec![key]));
    }

    pub(crate) fn search_cap(&self, start: PolyRef, goal: PolyRef) -> u32 {
        match self.may_reach(start, goal) {
            true => MAX_SEARCH_NODES,
            false => UNREACHABLE_SEARCH_NODES,
        }
    }

    fn may_reach(&self, start: PolyRef, goal: PolyRef) -> bool {
        self.reach(start, std::slice::from_ref(&goal))
            .is_none_or(|reach| reach.has(goal))
    }

    pub(crate) fn retain_reachable(&self, start: PolyRef, goals: &mut Vec<PolyRef>) {
        if let Some(reach) = self.reach(start, goals) {
            goals.retain(|&g| reach.has(g));
        }
    }

    pub(crate) fn island_map(&self) -> Option<RefMut<'_, IslandMap>> {
        let mut cache = self.islands.map.try_borrow_mut().ok()?;
        if cache
            .as_ref()
            .is_none_or(|m| m.epoch != self.poly_log.epoch)
        {
            *cache = Some(self.repair_islands(cache.take()));
        }
        RefMut::filter_map(cache, Option::as_mut).ok()
    }

    fn reach(&self, start: PolyRef, goals: &[PolyRef]) -> Option<Reach<'_>> {
        let map = self.island_map()?;
        let island = |r: PolyRef| map.of(r).unwrap_or(u32::MAX);
        let mut seen = vec![false; map.exits.len()];
        let first = map.of(start)?;
        let mut queue = VecDeque::from([first]);
        seen[first as usize] = true;
        let unseen = |seen: &[bool], g: &PolyRef| {
            (island(*g) as usize) < seen.len() && !seen[island(*g) as usize]
        };
        let mut left = goals.iter().filter(|g| unseen(&seen, g)).count();
        while let Some(a) = queue.pop_front().filter(|_| left > 0) {
            for &b in &map.exits[a as usize] {
                if !std::mem::replace(&mut seen[b as usize], true) {
                    left -= goals.iter().filter(|&&g| island(g) == b).count();
                    queue.push_back(b);
                }
            }
        }
        Some(Reach { map, seen })
    }

    /// Read whole when the log no longer tells what changed since `held`.
    fn repair_islands(&self, held: Option<IslandMap>) -> IslandMap {
        let held = held.and_then(|m| Some((self.poly_log.since(m.epoch)?, m.tiles)));
        let (stale, mut tiles) = match held {
            Some((changed, tiles)) => (parts::with_neighbours(&changed), tiles),
            None => (self.polygons.keys().copied().collect(), BTreeMap::new()),
        };
        #[cfg(test)]
        self.islands.read.set(self.islands.read.get() + stale.len());
        let mut read = Vec::new();
        for key in stale {
            match self.read_parts(key) {
                Some((p, borders)) => {
                    tiles.insert(key, p);
                    read.push((key, borders));
                }
                None => drop(tiles.remove(&key)),
            }
        }
        for (key, borders) in &read {
            parts::meet(&mut tiles, *key, borders);
        }
        let count = parts::join(&mut tiles);
        let mut map = IslandMap {
            epoch: self.poly_log.epoch,
            tiles,
            exits: vec![Vec::new(); count],
        };
        for (from, to) in self.link_steps() {
            let (Some(a), Some(b)) = (map.of(from), map.of(to)) else {
                continue;
            };
            if a != b && !map.exits[a as usize].contains(&b) {
                map.exits[a as usize].push(b);
            }
        }
        map
    }
}

struct Reach<'a> {
    map: RefMut<'a, IslandMap>,
    seen: Vec<bool>,
}

impl Reach<'_> {
    fn has(&self, r: PolyRef) -> bool {
        self.map
            .of(r)
            .is_some_and(|i| self.seen.get(i as usize).copied().unwrap_or(false))
    }
}

#[cfg(test)]
mod tests;
