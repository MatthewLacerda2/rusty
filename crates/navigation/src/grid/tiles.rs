//! Tiles of `side` columns, keyed on the world lattice (`(x, z).div_euclid(side)` in cells), so
//! a key never depends on the bounds. [`TileGrid`] is a bake's span store: a span id is its tile's
//! `base` plus its index there.

use std::ops::Range;

use super::NavSpan;
use crate::bake::CellRect;

pub type TileKey = (i32, i32);

const NONE: u32 = u32::MAX;

/// Unity's ceiling.
pub const MAX_TILE_SIDE: i32 = 1_024;

/// `origin`: the world column (in cells) of graph cell `(0, 0)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lattice {
    pub side: i32,
    pub origin: (i32, i32),
    pub width: i32,
    pub height: i32,
}

impl Lattice {
    pub fn new(origin: (i32, i32), width: i32, height: i32, side: i32) -> Self {
        Self {
            side: side.max(1),
            origin,
            width,
            height,
        }
    }

    pub fn shift(&mut self, by: TileKey) {
        let s = self.side;
        self.origin = (self.origin.0 + by.0 * s, self.origin.1 + by.1 * s);
    }

    pub fn key_of(&self, gx: i32, gz: i32) -> TileKey {
        (
            self.split(gx + self.origin.0).0,
            self.split(gz + self.origin.1).0,
        )
    }

    /// Its tile, its place there. Asked per span: a shift beats a division.
    fn split(&self, v: i32) -> (i32, i32) {
        let s = self.side;
        match s.count_ones() == 1 {
            true => (v >> s.trailing_zeros(), v & (s - 1)),
            false => (v.div_euclid(s), v.rem_euclid(s)),
        }
    }

    /// Row-major.
    pub fn local(&self, gx: i32, gz: i32) -> usize {
        let (lx, lz) = (
            self.split(gx + self.origin.0).1,
            self.split(gz + self.origin.1).1,
        );
        (lz * self.side + lx) as usize
    }

    /// Past the bounds too.
    pub fn span(&self, key: TileKey) -> CellRect {
        let x0 = key.0 * self.side - self.origin.0;
        let z0 = key.1 * self.side - self.origin.1;
        CellRect {
            x0,
            z0,
            x1: x0 + self.side - 1,
            z1: z0 + self.side - 1,
        }
    }

    pub fn rect(&self, key: TileKey) -> Option<CellRect> {
        self.span(key).intersection(self.all())
    }

    pub fn all(&self) -> CellRect {
        CellRect {
            x0: 0,
            z0: 0,
            x1: self.width - 1,
            z1: self.height - 1,
        }
    }

    pub fn keys_over(&self, r: CellRect) -> impl Iterator<Item = TileKey> {
        let (lo, hi) = (self.key_of(r.x0, r.z0), self.key_of(r.x1, r.z1));
        (lo.1..=hi.1).flat_map(move |tz| (lo.0..=hi.0).map(move |tx| (tx, tz)))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Tile {
    pub key: TileKey,
    pub base: u32,
    cap: u32,
    pub cell_start: Vec<u32>,
}

impl Tile {
    pub fn len(&self) -> u32 {
        self.cell_start.last().copied().unwrap_or(0)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct TileGrid {
    lattice: Lattice,
    first: TileKey,
    across: i32,
    lookup: Vec<u32>,
    tiles: Vec<Option<Tile>>,
    free: Vec<u32>,
    pub dead: u32,
}

impl std::ops::Deref for TileGrid {
    type Target = Lattice;

    fn deref(&self) -> &Lattice {
        &self.lattice
    }
}

impl TileGrid {
    pub fn new(lattice: Lattice) -> Self {
        let Lattice {
            side,
            origin,
            width,
            height,
        } = lattice;
        let tile = |v: i32| v.div_euclid(side);
        let first = (tile(origin.0), tile(origin.1));
        let across = tile(origin.0 + width.max(1) - 1) - first.0 + 1;
        let down = tile(origin.1 + height.max(1) - 1) - first.1 + 1;
        Self {
            lattice,
            first,
            across,
            lookup: vec![NONE; (across * down) as usize],
            tiles: Vec::new(),
            free: Vec::new(),
            dead: 0,
        }
    }

    fn slot_at(&self, key: TileKey) -> Option<usize> {
        let (tx, tz) = (key.0 - self.first.0, key.1 - self.first.1);
        if tx < 0 || tz < 0 || tx >= self.across {
            return None;
        }
        let slot = *self.lookup.get((tz * self.across + tx) as usize)?;
        (slot != NONE).then_some(slot as usize)
    }

    pub fn tile(&self, key: TileKey) -> Option<&Tile> {
        self.tiles[self.slot_at(key)?].as_ref()
    }

    pub fn keys(&self) -> Vec<TileKey> {
        let mut keys: Vec<TileKey> = self.tiles.iter().flatten().map(|t| t.key).collect();
        keys.sort_unstable();
        keys
    }

    #[cfg(test)]
    pub fn count(&self) -> usize {
        self.tiles.iter().flatten().count()
    }

    pub fn range(&self, gx: i32, gz: i32) -> Range<usize> {
        let (tx, lx) = self.split(gx + self.origin.0);
        let (tz, lz) = self.split(gz + self.origin.1);
        let Some(t) = self.tile((tx, tz)) else {
            return 0..0;
        };
        let l = (lz * self.side + lx) as usize;
        let base = t.base as usize;
        base + t.cell_start[l] as usize..base + t.cell_start[l + 1] as usize
    }

    /// In place when the spans fit the tile's range; an empty tile is removed.
    pub fn write(
        &mut self,
        key: TileKey,
        starts: Vec<u32>,
        spans: &[NavSpan],
        store: &mut Vec<NavSpan>,
    ) {
        let len = spans.len() as u32;
        if len == 0 {
            self.remove(key, store);
            return;
        }
        let slot = match self.slot_at(key) {
            Some(slot) => slot,
            None => self.claim(key),
        };
        let t = self.tiles[slot].get_or_insert_with(|| Tile {
            key,
            base: store.len() as u32,
            cap: 0,
            cell_start: Vec::new(),
        });
        let old_len = t.len();
        let at_end = (t.base + t.cap) as usize == store.len();
        if len <= t.cap {
            self.dead = self.dead + old_len - len;
        } else if at_end {
            self.dead -= t.cap - old_len;
            store.truncate(t.base as usize);
            t.cap = len;
        } else {
            self.dead += old_len;
            t.base = store.len() as u32;
            t.cap = len;
        }
        let base = t.base as usize;
        if store.len() < base + len as usize {
            store.resize(base + len as usize, spans[0]);
        }
        store[base..base + len as usize].copy_from_slice(spans);
        t.cell_start = starts;
    }

    fn claim(&mut self, key: TileKey) -> usize {
        let slot = self.free.pop().map_or(self.tiles.len(), |s| s as usize);
        if slot == self.tiles.len() {
            self.tiles.push(None);
        }
        let (tx, tz) = (key.0 - self.first.0, key.1 - self.first.1);
        self.lookup[(tz * self.across + tx) as usize] = slot as u32;
        slot
    }

    fn remove(&mut self, key: TileKey, store: &mut Vec<NavSpan>) {
        let Some(slot) = self.slot_at(key) else {
            return;
        };
        let Some(t) = self.tiles[slot].take() else {
            return;
        };
        let (tx, tz) = (key.0 - self.first.0, key.1 - self.first.1);
        self.lookup[(tz * self.across + tx) as usize] = NONE;
        self.free.push(slot as u32);
        if (t.base + t.cap) as usize == store.len() {
            store.truncate(t.base as usize);
            self.dead -= t.cap - t.len();
        } else {
            self.dead += t.len();
        }
    }
}
