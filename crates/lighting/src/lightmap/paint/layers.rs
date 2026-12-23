use super::super::input::BakeMesh;
use super::{Drawn, Paint};

/// A slot's samples as drawn.
#[derive(Clone, Debug)]
pub(in crate::lightmap) struct Coat {
    pub sides: Vec<u32>,
    pub drawn: Vec<Drawn>,
}

impl Coat {
    /// Its emission thinned to the `share` its material's own keeps.
    pub fn thinned(&self, share: f32) -> Self {
        let thin = |&[a, e]: &Drawn| [a, e * share];
        Self {
            sides: self.sides.clone(),
            drawn: self.drawn.iter().map(thin).collect(),
        }
    }

    /// `over` drawn on the same triangles: its albedo where it `covers`, both emissions at
    /// their shares.
    pub fn layer(&mut self, over: &Self, covers: bool, (under_share, over_share): (f32, f32)) {
        for (under, over) in self.drawn.iter_mut().zip(&over.drawn) {
            if covers {
                under[0] = over[0];
            }
            under[1] = under[1] * under_share + over[1] * over_share;
        }
    }

    pub fn paint(&self) -> Paint {
        Paint::of(&self.sides, &self.drawn)
    }
}

impl BakeMesh {
    /// Each painted run's averages, which its picks and weights read, from its paint.
    pub(in crate::lightmap) fn settle_paints(&mut self) {
        for r in 0..self.runs.len() {
            let Some(paint) = self.runs[r].paint.clone() else {
                continue;
            };
            let first = self.run_start(r) as usize;
            let corners = self.indices[first..].chunks_exact(3);
            let areas = corners.map(|t| {
                let [a, b, c] = [t[0], t[1], t[2]].map(|i| self.positions[i as usize]);
                (b - a).cross(c - a).length() * 0.5
            });
            [self.runs[r].albedo, self.runs[r].emissive] = paint.average(areas);
        }
    }
}
