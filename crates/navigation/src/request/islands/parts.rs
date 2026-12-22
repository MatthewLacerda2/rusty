//! A tile's parts: its polygons that reach one another without leaving it, and where each part
//! crosses a border.

use std::collections::{BTreeMap, BTreeSet};

use crate::poly::{PolyRef, SIDE};
use crate::{NavigationGraph, TileKey};

/// Numbered by their lowest polygon.
#[derive(Debug, PartialEq)]
pub(super) struct Parts {
    of: Vec<u16>,
    /// A part, and a part of another tile it opens onto ([`meet`]).
    ways: Vec<(u16, TileKey, u16)>,
    islands: Vec<u32>,
}

impl Parts {
    pub fn island_of(&self, poly: u16) -> Option<u32> {
        let part = *self.of.get(poly as usize)?;
        self.islands.get(part as usize).copied()
    }

    pub fn heap_bytes(&self) -> usize {
        self.of.capacity() * 2
            + self.ways.capacity() * std::mem::size_of::<(u16, TileKey, u16)>()
            + self.islands.capacity() * 4
    }
}

/// The tiles whose parts a change over `changed` can move: a border's portals read both sides.
pub(super) fn with_neighbours(changed: &BTreeSet<TileKey>) -> BTreeSet<TileKey> {
    let around = |&(x, z): &TileKey| SIDE.iter().map(move |s| (x + s.0, z + s.1));
    let mut out: BTreeSet<TileKey> = changed.iter().flat_map(around).collect();
    out.extend(changed);
    out
}

impl NavigationGraph {
    /// `None` for a tile with no polygon.
    pub(super) fn read_parts(&self, tile: TileKey) -> Option<(Parts, Borders)> {
        let n = self.polygons.get(&tile)?.polys.len();
        let mut sets = Sets::new(n);
        let mut borders = Vec::new();
        for poly in 0..n as u16 {
            for p in self.portals(PolyRef { tile, poly }) {
                match p.to.tile == tile {
                    true => sets.join(poly.into(), p.to.poly.into()),
                    false => borders.push((poly, p.to)),
                }
            }
        }
        let (of, count) = sets.numbered();
        let of: Vec<u16> = of.into_iter().map(|p| p as u16).collect();
        borders.iter_mut().for_each(|w| w.0 = of[w.0 as usize]);
        let parts = Parts {
            of,
            ways: Vec::new(),
            islands: vec![0; count],
        };
        Some((parts, borders))
    }
}

/// A part, and a polygon of another tile.
pub(super) type Borders = Vec<(u16, PolyRef)>;

/// Once every tile `key` leads to is read. A border holds many portals and few parts.
pub(super) fn meet(tiles: &mut BTreeMap<TileKey, Parts>, key: TileKey, borders: &Borders) {
    let far = |to: PolyRef| Some((to.tile, *tiles.get(&to.tile)?.of.get(to.poly as usize)?));
    let ways = borders.iter().filter_map(|&(part, to)| {
        let (tile, other) = far(to)?;
        Some((part, tile, other))
    });
    let ways: BTreeSet<_> = ways.collect();
    if let Some(t) = tiles.get_mut(&key) {
        t.ways = ways.into_iter().collect();
    }
}

/// Numbers the islands; how many there are.
pub(super) fn join(tiles: &mut BTreeMap<TileKey, Parts>) -> usize {
    let mut first = BTreeMap::new();
    let mut n = 0;
    for (&key, t) in tiles.iter() {
        first.insert(key, n);
        n += t.islands.len();
    }
    let mut sets = Sets::new(n);
    for (key, t) in tiles.iter() {
        for &(part, tile, far) in &t.ways {
            if let Some(base) = first.get(&tile) {
                sets.join(first[key] + part as usize, base + far as usize);
            }
        }
    }
    let (of, count) = sets.numbered();
    let mut of = of.into_iter();
    for t in tiles.values_mut() {
        t.islands
            .iter_mut()
            .zip(&mut of)
            .for_each(|(i, id)| *i = id);
    }
    count
}

/// Union-find, a set led by its lowest member.
struct Sets(Vec<u32>);

impl Sets {
    fn new(n: usize) -> Self {
        Self((0..n as u32).collect())
    }

    fn lead(&mut self, mut i: usize) -> usize {
        while self.0[i] as usize != i {
            self.0[i] = self.0[self.0[i] as usize];
            i = self.0[i] as usize;
        }
        i
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.lead(a), self.lead(b));
        self.0[a.max(b)] = a.min(b) as u32;
    }

    fn numbered(mut self) -> (Vec<u32>, usize) {
        let mut count = 0;
        let mut out = vec![0; self.0.len()];
        for i in 0..out.len() {
            out[i] = match self.lead(i) {
                lead if lead == i => {
                    count += 1;
                    count - 1
                }
                lead => out[lead],
            };
        }
        (out, count as usize)
    }
}
