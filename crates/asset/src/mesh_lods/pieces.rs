//! `meshopt` takes a small closed part down to a spike: a part that loses its bulk stays as it
//! was in the level before.

use glam::Vec3;

use super::source::Source;

/// A part with less of its area left has lost its shape: a box of 12 triangles keeps 58% of it as
/// a tetrahedron, a sphere 80% at 32 triangles.
const KEPT_AREA: f32 = 2.0 / 3.0;

pub(super) struct Pieces<'a> {
    positions: &'a [[f32; 3]],
    /// Per vertex, its connected piece; vertices at one position are one.
    of: Vec<u32>,
    count: usize,
}

impl<'a> Pieces<'a> {
    pub fn of(source: &'a Source) -> Self {
        let mut parent: Vec<u32> = source.welded.clone();
        for t in source.indices.chunks_exact(3) {
            let a = root(&mut parent, t[0]);
            for &i in &t[1..] {
                let b = root(&mut parent, i);
                parent[b as usize] = a;
            }
        }
        let roots: Vec<u32> = (0..parent.len() as u32)
            .map(|v| root(&mut parent, v))
            .collect();
        let mut number = vec![u32::MAX; roots.len()];
        let mut count = 0;
        let numbered = roots.iter().map(|&r| {
            let n = &mut number[r as usize];
            if *n == u32::MAX {
                *n = count;
                count += 1;
            }
            *n
        });
        Self {
            of: numbered.collect(),
            count: count as usize,
            positions: &source.positions,
        }
    }

    /// `coarse`, with each piece it spoilt as `finer` has it; both simplify `full`.
    pub fn keep_solid(&self, full: &[u32], finer: &[u32], coarse: Vec<u32>) -> Vec<u32> {
        let (was, is) = (self.areas(full), self.areas(&coarse));
        let spoilt: Vec<bool> = (was.iter().zip(&is))
            .map(|(was, is)| *is < was * KEPT_AREA)
            .collect();
        if !spoilt.contains(&true) {
            return coarse;
        }
        let is_spoilt = |t: &&[u32]| spoilt[self.of[t[0] as usize] as usize];
        let kept = coarse.chunks_exact(3).filter(|t| !is_spoilt(t)).flatten();
        let mut out: Vec<u32> = kept.copied().collect();
        out.extend(finer.chunks_exact(3).filter(is_spoilt).flatten());
        out
    }

    fn areas(&self, triangles: &[u32]) -> Vec<f32> {
        let mut out = vec![0.0; self.count];
        for t in triangles.chunks_exact(3) {
            let [a, b, c] = [t[0], t[1], t[2]].map(|i| Vec3::from(self.positions[i as usize]));
            out[self.of[t[0] as usize] as usize] += (b - a).cross(c - a).length();
        }
        out
    }
}

fn root(parent: &mut [u32], mut v: u32) -> u32 {
    while parent[v as usize] != v {
        let up = parent[parent[v as usize] as usize];
        parent[v as usize] = up;
        v = up;
    }
    v
}
