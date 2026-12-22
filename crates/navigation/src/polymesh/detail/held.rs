//! Which triangle holds each sample, followed through splits rather than searched for again.

use super::{tri_height, weights, Pt, Sample, EPS};

/// The error of a sample already in the mesh, or in no triangle: never the worst.
pub(super) const USED: f32 = f32::NEG_INFINITY;

/// The first triangle holding a sample, and how far its height is off there.
#[derive(Clone, Copy)]
pub(super) struct Held {
    tri: usize,
    pub err: f32,
}

/// A split triangle, where its pieces begin, and how many there are.
pub(super) struct Cut {
    was: usize,
    at: usize,
    pieces: usize,
}

impl Held {
    pub fn find(pts: &[Pt], tris: &[[u8; 3]], from: usize, s: Sample) -> Self {
        let found = tris[from..].iter().enumerate();
        let mut found = found.filter_map(|(i, t)| Some((from + i, height_in(pts, *t, s)?)));
        found.next().map_or(
            Self {
                tri: usize::MAX,
                err: USED,
            },
            |(tri, h)| Self {
                tri,
                err: (h - s.y).abs(),
            },
        )
    }

    /// What `find` would give after a split, read from the pieces while its triangle stands.
    pub fn follow(&mut self, pts: &[Pt], tris: &[[u8; 3]], cuts: &[Cut], s: Sample) {
        let used = self.err == USED && self.tri != usize::MAX;
        let mut shift = 0;
        for c in cuts.iter().take_while(|c| c.was <= self.tri) {
            if c.was == self.tri {
                *self = Self::find(pts, tris, c.at, s);
                shift = 0;
                break;
            }
            let pieces = &tris[..c.at + c.pieces];
            let piece = Self::find(pts, pieces, c.at, s);
            if piece.tri != usize::MAX {
                *self = piece;
                shift = 0;
                break;
            }
            shift = c.at + c.pieces - (c.was + 1);
        }
        if self.tri != usize::MAX {
            self.tri += shift;
        }
        if used {
            self.err = USED;
        }
    }
}

pub(super) fn split(pts: &mut Vec<Pt>, tris: &mut Vec<[u8; 3]>, p: Pt) -> Vec<Cut> {
    let at = pts.len() as u8;
    pts.push(p);
    let mut next = Vec::with_capacity(tris.len() + 2);
    let mut cuts = Vec::new();
    for (was, &t) in tris.iter().enumerate() {
        let Some(w) = weights(
            pts[t[0] as usize],
            pts[t[1] as usize],
            pts[t[2] as usize],
            (p.0, p.1),
        ) else {
            next.push(t);
            continue;
        };
        let from = next.len();
        // A piece's area is the weight of the corner it leaves out.
        for (sub, w) in [
            ([t[0], t[1], at], w[2]),
            ([t[1], t[2], at], w[0]),
            ([t[2], t[0], at], w[1]),
        ] {
            if w > EPS {
                next.push(sub);
            }
        }
        cuts.push(Cut {
            was,
            at: from,
            pieces: next.len() - from,
        });
    }
    *tris = next;
    cuts
}

fn height_in(pts: &[Pt], t: [u8; 3], s: Sample) -> Option<f32> {
    let [a, b, c] = t.map(|i| pts[i as usize]);
    tri_height(a, b, c, (s.x as f32, s.z as f32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn a_followed_sample_is_where_a_search_finds_it(
            cuts in prop::collection::vec((0i32..=24, 0i32..=24), 1..24),
        ) {
            let corner = |x: f32, z: f32, y: f32| (x, z, y);
            let mut pts = vec![corner(0.0, 0.0, 0.0), corner(0.0, 24.0, 1.0), corner(24.0, 24.0, 0.5), corner(24.0, 0.0, 2.0)];
            let mut tris = vec![[0u8, 1, 2], [0, 2, 3]];
            // Past the outline too: what no triangle holds stays in none.
            let samples: Vec<Sample> = (-1..=25)
                .flat_map(|x| (-1..=25).map(move |z| Sample { x, z, y: 0.3 }))
                .collect();
            let find = |pts: &[Pt], tris: &[[u8; 3]]| -> Vec<(usize, f32)> {
                samples.iter().map(|&s| Held::find(pts, tris, 0, s)).map(|h| (h.tri, h.err)).collect()
            };
            let mut held: Vec<Held> = samples.iter().map(|&s| Held::find(&pts, &tris, 0, s)).collect();
            for (i, (x, z)) in cuts.into_iter().enumerate() {
                let done = split(&mut pts, &mut tris, (x as f32, z as f32, i as f32 * 0.1));
                for (h, &s) in held.iter_mut().zip(&samples) {
                    h.follow(&pts, &tris, &done, s);
                }
                let now: Vec<_> = held.iter().map(|h| (h.tri, h.err)).collect();
                prop_assert_eq!(now, find(&pts, &tris));
            }
        }
    }
}
