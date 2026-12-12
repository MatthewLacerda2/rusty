//! A goal whose island the start's links never reach is unreachable for any mask, so its search is
//! capped at [`UNREACHABLE_SEARCH_NODES`]. The map is rebuilt, one pass, after the polygons change.

use std::cell::{RefCell, RefMut};
use std::collections::VecDeque;

use super::super::astar::MAX_SEARCH_NODES;
use super::super::poly::PolyRef;
use super::super::NavigationGraph;
use rusty_core::collections::Map;

/// Room to walk the partial path well toward the goal.
pub const UNREACHABLE_SEARCH_NODES: u32 = 4_096;

pub(crate) struct IslandMap {
    epoch: u64,
    island: Map<PolyRef, u32>,
    pub sizes: Vec<usize>,
    exits: Vec<Vec<u32>>,
}

impl IslandMap {
    pub(crate) fn of(&self, r: PolyRef) -> Option<u32> {
        self.island.get(&r).copied()
    }
}

#[derive(Default)]
pub(crate) struct Islands {
    map: RefCell<Option<IslandMap>>,
    #[cfg(test)]
    pub(crate) builds: std::cell::Cell<u32>,
}

impl Islands {
    /// About: a map entry is counted at its key and value's size.
    pub(crate) fn heap_bytes(&self) -> usize {
        let map = self.map.borrow();
        map.as_ref().map_or(0, |m| {
            let entry = std::mem::size_of::<(PolyRef, u32)>() + 1;
            let exits: usize = m.exits.iter().map(|e| e.capacity() * 4).sum();
            m.island.capacity() * entry + m.sizes.capacity() * 8 + exits
        })
    }
}

impl NavigationGraph {
    /// A bench hook: the island map dropped, so the next query builds it, as a first path does.
    #[doc(hidden)]
    pub fn forget_islands(&self) {
        if let Ok(mut map) = self.islands.map.try_borrow_mut() {
            *map = None;
        }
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
            *cache = Some(self.build_islands());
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

    fn build_islands(&self) -> IslandMap {
        #[cfg(test)]
        self.islands.builds.set(self.islands.builds.get() + 1);
        let mut island: Map<PolyRef, u32> = Map::default();
        let mut sizes = Vec::new();
        let mut queue = VecDeque::new();
        for start in self.poly_refs() {
            if island.contains_key(&start) {
                continue;
            }
            let id = sizes.len() as u32;
            island.insert(start, id);
            queue.push_back(start);
            let mut size = 0;
            while let Some(here) = queue.pop_front() {
                size += 1;
                for p in self.portals(here) {
                    if let std::collections::hash_map::Entry::Vacant(e) = island.entry(p.to) {
                        e.insert(id);
                        queue.push_back(p.to);
                    }
                }
            }
            sizes.push(size);
        }
        let mut exits = vec![Vec::new(); sizes.len()];
        for r in self.poly_refs() {
            for m in self.poly_link_moves(r) {
                let (a, b) = (island[&r], island.get(&m.to).copied().unwrap_or(island[&r]));
                if a != b && !exits[a as usize].contains(&b) {
                    exits[a as usize].push(b);
                }
            }
        }
        IslandMap {
            epoch: self.poly_log.epoch,
            island,
            sizes,
            exits,
        }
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
