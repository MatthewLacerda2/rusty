//! One tile's walkable spans and their connections, kept only where both spans link back, so a
//! contour walk never meets a one-way edge.

use crate::{NavigationGraph, SpanRef, TileKey, NOT_WALKABLE_AREA};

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
}

impl Compact {
    pub fn new(g: &NavigationGraph, key: TileKey) -> Self {
        let side = g.tiles.side;
        let origin = (
            key.0 * side - g.tiles.origin.0,
            key.1 * side - g.tiles.origin.1,
        );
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
        };
        c.connect(g);
        c
    }

    fn connect(&mut self, g: &NavigationGraph) {
        for i in 0..self.spans.len() {
            let s = self.spans[i].span;
            for d in 0..4 {
                let Some(n) = linked(g, s, d) else {
                    continue;
                };
                let (lx, lz) = (n.gx - self.origin.0, n.gz - self.origin.1);
                let inside = (0..self.side).contains(&lx) && (0..self.side).contains(&lz);
                self.spans[i].con[d] = match inside {
                    true => self.find(lx, lz, n).map_or(Con::None, Con::Inner),
                    false => Con::Edge,
                };
            }
        }
    }

    fn find(&self, lx: i32, lz: i32, s: SpanRef) -> Option<u32> {
        let cell = (lz * self.side + lx) as usize;
        (self.cell_start[cell]..self.cell_start[cell + 1])
            .find(|&i| self.spans[i as usize].span == s)
    }

    pub fn cell(&self, i: usize) -> (i32, i32) {
        let s = self.spans[i].span;
        (s.gx - self.origin.0, s.gz - self.origin.1)
    }
}

pub(super) fn linked(g: &NavigationGraph, s: SpanRef, d: usize) -> Option<SpanRef> {
    let n = g.link_to(s, s.gx + DX[d], s.gz + DZ[d])?;
    let walkable = |r: SpanRef| g.spans[r.index as usize].area != NOT_WALKABLE_AREA;
    (walkable(s) && walkable(n) && g.link_to(n, s.gx, s.gz) == Some(s)).then_some(n)
}
