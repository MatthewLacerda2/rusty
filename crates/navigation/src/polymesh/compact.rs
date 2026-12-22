//! One tile's walkable spans and their connections, kept only where both spans link back, so a
//! contour walk never meets a one-way edge.

use crate::{SpanGrid, SpanRef, TileKey, NOT_WALKABLE_AREA};

/// Recast's directions: −x, +z, +x, −z.
pub(super) const DX: [i32; 4] = [-1, 0, 1, 0];
pub(super) const DZ: [i32; 4] = [0, 1, 0, -1];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Con {
    None,
    Inner(u32),
    Edge,
}

pub(super) struct CSpan {
    pub span: SpanRef,
    pub area: u8,
    pub con: [Con; 4],
}

pub(super) struct Compact {
    pub side: i32,
    /// The graph cell of local `(0, 0)`.
    pub origin: (i32, i32),
    pub cell_start: Vec<u32>,
    pub spans: Vec<CSpan>,
    /// Where the tile's spans begin in the grid's store, and how many there are.
    pub base: usize,
    pub stored: usize,
}

impl Compact {
    pub fn new(g: &SpanGrid, key: TileKey) -> Self {
        let side = g.tiles.side;
        let origin = (
            key.0 * side - g.tiles.origin.0,
            key.1 * side - g.tiles.origin.1,
        );
        let tile = g.tiles.tile(key);
        let (base, stored) = tile.map_or((0, 0), |t| (t.base as usize, t.len() as usize));
        let mut cell_start = Vec::with_capacity((side * side) as usize + 1);
        let mut spans = Vec::new();
        cell_start.push(0);
        for lz in 0..side {
            for lx in 0..side {
                let (gx, gz) = (origin.0 + lx, origin.1 + lz);
                for index in g.span_range(gx, gz) {
                    let area = g.spans[index].area;
                    if area != NOT_WALKABLE_AREA {
                        let span = SpanRef {
                            gx,
                            gz,
                            index: index as u32,
                        };
                        let con = [Con::None; 4];
                        spans.push(CSpan { span, area, con });
                    }
                }
                cell_start.push(spans.len() as u32);
            }
        }
        let mut c = Self {
            side,
            origin,
            cell_start,
            spans,
            base,
            stored,
        };
        c.connect(g);
        c
    }

    /// Within the tile every link is read once, from each side, then matched.
    fn connect(&mut self, g: &SpanGrid) {
        let Some(tile) = g.tiles.tile(g.tiles.key_of(self.origin.0, self.origin.1)) else {
            return;
        };
        let range = |lx: i32, lz: i32| {
            let l = (lz * self.side + lx) as usize;
            self.base + tile.cell_start[l] as usize..self.base + tile.cell_start[l + 1] as usize
        };
        let inside = |v: i32| (0..self.side).contains(&v);
        let ways: Vec<[Option<u32>; 4]> = (0..self.spans.len())
            .map(|i| {
                let (s, (lx, lz)) = (self.spans[i].span, self.cell(i));
                [0, 1, 2, 3].map(|d| {
                    let (nx, nz) = (lx + DX[d], lz + DZ[d]);
                    (inside(nx) && inside(nz))
                        .then(|| g.link_among(s, range(nx, nz)))
                        .flatten()
                })
            })
            .collect();
        let mut local = vec![u32::MAX; self.stored];
        for (i, s) in self.spans.iter().enumerate() {
            local[s.span.index as usize - self.base] = i as u32;
        }
        for i in 0..self.spans.len() {
            let (s, (lx, lz)) = (self.spans[i].span, self.cell(i));
            for d in 0..4 {
                let edge = !(inside(lx + DX[d]) && inside(lz + DZ[d]));
                self.spans[i].con[d] = match ways[i][d] {
                    Some(n) => match local[n as usize - self.base] {
                        u32::MAX => Con::None,
                        n if ways[n as usize][(d + 2) & 3] == Some(s.index) => Con::Inner(n),
                        _ => Con::None,
                    },
                    None if edge && linked(g, s, d).is_some() => Con::Edge,
                    None => Con::None,
                };
            }
        }
    }

    pub fn cell(&self, i: usize) -> (i32, i32) {
        let s = self.spans[i].span;
        (s.gx - self.origin.0, s.gz - self.origin.1)
    }
}

pub(super) fn linked(g: &SpanGrid, s: SpanRef, d: usize) -> Option<SpanRef> {
    let n = g.link_to(s, s.gx + DX[d], s.gz + DZ[d])?;
    let walkable = |r: SpanRef| g.spans[r.index as usize].area != NOT_WALKABLE_AREA;
    (walkable(s) && walkable(n) && g.link_to(n, s.gx, s.gz) == Some(s)).then_some(n)
}
