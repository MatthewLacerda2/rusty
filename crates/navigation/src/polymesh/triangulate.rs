//! Recast's ear clipping (`triangulate` in RecastMesh.cpp), on integer corners so every test is
//! exact: the ear with the shortest diagonal goes first, and a loose test takes over where the
//! strict one finds none (an outline touching itself). Outlines run the way the contour walk gives
//! them, Recast's winding, where `left` is a negative cross product.

type P = (i32, i32);

const EAR: usize = 1 << 31;
const MASK: usize = EAR - 1;

fn area2(a: P, b: P, c: P) -> i64 {
    let (ax, az, bx, bz, cx, cz) = (
        i64::from(a.0),
        i64::from(a.1),
        i64::from(b.0),
        i64::from(b.1),
        i64::from(c.0),
        i64::from(c.1),
    );
    (bx - ax) * (cz - az) - (cx - ax) * (bz - az)
}

pub(super) fn left(a: P, b: P, c: P) -> bool {
    area2(a, b, c) < 0
}

pub(super) fn left_on(a: P, b: P, c: P) -> bool {
    area2(a, b, c) <= 0
}

fn collinear(a: P, b: P, c: P) -> bool {
    area2(a, b, c) == 0
}

fn intersect_prop(a: P, b: P, c: P, d: P) -> bool {
    if collinear(a, b, c) || collinear(a, b, d) || collinear(c, d, a) || collinear(c, d, b) {
        return false;
    }
    (left(a, b, c) ^ left(a, b, d)) && (left(c, d, a) ^ left(c, d, b))
}

fn between(a: P, b: P, c: P) -> bool {
    if !collinear(a, b, c) {
        return false;
    }
    let within = |lo: i32, hi: i32, v: i32| (lo <= v && v <= hi) || (lo >= v && v >= hi);
    match a.0 != b.0 {
        true => within(a.0, b.0, c.0),
        false => within(a.1, b.1, c.1),
    }
}

fn intersect(a: P, b: P, c: P, d: P) -> bool {
    intersect_prop(a, b, c, d)
        || between(a, b, c)
        || between(a, b, d)
        || between(c, d, a)
        || between(c, d, b)
}

struct Ring<'a> {
    verts: &'a [P],
    ids: Vec<usize>,
}

impl Ring<'_> {
    fn n(&self) -> usize {
        self.ids.len()
    }
    fn at(&self, i: usize) -> P {
        self.verts[self.ids[i] & MASK]
    }
    fn next(&self, i: usize) -> usize {
        (i + 1) % self.n()
    }
    fn prev(&self, i: usize) -> usize {
        (i + self.n() - 1) % self.n()
    }

    /// No outline edge crosses the diagonal `i`–`j`.
    fn diagonalie(&self, i: usize, j: usize, loose: bool) -> bool {
        let (d0, d1) = (self.at(i), self.at(j));
        for k in 0..self.n() {
            let k1 = self.next(k);
            if k == i || k1 == i || k == j || k1 == j {
                continue;
            }
            let (p0, p1) = (self.at(k), self.at(k1));
            if d0 == p0 || d1 == p0 || d0 == p1 || d1 == p1 {
                continue;
            }
            let hit = match loose {
                true => intersect_prop(d0, d1, p0, p1),
                false => intersect(d0, d1, p0, p1),
            };
            if hit {
                return false;
            }
        }
        true
    }

    fn in_cone(&self, i: usize, j: usize, loose: bool) -> bool {
        let (pi, pj) = (self.at(i), self.at(j));
        let (pi1, pin1) = (self.at(self.next(i)), self.at(self.prev(i)));
        let l = |a, b, c| {
            if loose {
                left_on(a, b, c)
            } else {
                left(a, b, c)
            }
        };
        if left_on(pin1, pi, pi1) {
            return l(pi, pj, pin1) && l(pj, pi, pi1);
        }
        !(left_on(pi, pj, pi1) && left_on(pj, pi, pin1))
    }

    fn diagonal(&self, i: usize, j: usize, loose: bool) -> bool {
        self.in_cone(i, j, loose) && self.diagonalie(i, j, loose)
    }

    fn mark(&mut self, i: usize) {
        let ear = self.diagonal(self.prev(i), self.next(i), false);
        self.ids[i] = (self.ids[i] & MASK) | if ear { EAR } else { 0 };
    }

    /// The ear (by its first corner) with the shortest diagonal.
    fn shortest(&self, loose: bool) -> Option<usize> {
        let mut best: Option<(i64, usize)> = None;
        for i in 0..self.n() {
            let (i1, i2) = (self.next(i), self.next(self.next(i)));
            let ear = match loose {
                false => self.ids[i1] & EAR != 0,
                true => self.diagonal(i, i2, true),
            };
            if ear {
                let (p0, p2) = (self.at(i), self.at(i2));
                let (dx, dz) = (i64::from(p2.0 - p0.0), i64::from(p2.1 - p0.1));
                let len = dx * dx + dz * dz;
                if best.is_none_or(|(b, _)| len < b) {
                    best = Some((len, i));
                }
            }
        }
        best.map(|(_, i)| i)
    }
}

/// Triangles over `verts`, an outline in the contour walk's winding; partial when the outline is
/// malformed, as Recast keeps what it clipped.
pub(super) fn triangulate(verts: &[P]) -> Vec<[usize; 3]> {
    let mut ring = Ring {
        verts,
        ids: (0..verts.len()).collect(),
    };
    let mut tris = Vec::new();
    if ring.n() < 3 {
        return tris;
    }
    for i in 0..ring.n() {
        ring.mark(i);
    }
    while ring.n() > 3 {
        let Some(i) = ring.shortest(false).or_else(|| ring.shortest(true)) else {
            return tris;
        };
        let i1 = ring.next(i);
        let i2 = ring.next(i1);
        tris.push([ring.ids[i] & MASK, ring.ids[i1] & MASK, ring.ids[i2] & MASK]);
        ring.ids.remove(i1);
        let i1 = if i1 >= ring.n() { 0 } else { i1 };
        let i = ring.prev(i1);
        ring.mark(i);
        ring.mark(i1);
    }
    tris.push([ring.ids[0] & MASK, ring.ids[1] & MASK, ring.ids[2] & MASK]);
    tris
}
