use glam::{Mat4, Vec3};

use super::super::air::{Air, CELLS, SIDE};
use super::super::cut::NONE;

/// A box, placed: the unit cube about the origin under a matrix.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Volume {
    to_world: Mat4,
    to_box: Mat4,
}

impl Volume {
    /// `None` for one with no inside.
    pub fn new(to_world: Mat4) -> Option<Self> {
        let to_box = to_world.inverse();
        let sound = to_world.is_finite() && to_box.is_finite() && to_world.determinant() != 0.0;
        sound.then_some(Self { to_world, to_box })
    }

    fn size(&self) -> f32 {
        self.to_world.determinant().abs()
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        let half = |k: usize| self.to_world.col(k).truncate().abs() * 0.5;
        let (at, half) = (self.to_world.w_axis.truncate(), half(0) + half(1) + half(2));
        (at - half, at + half)
    }

    pub fn holds(&self, p: Vec3) -> bool {
        self.to_box.transform_point3(p).abs().max_element() <= 0.5
    }
}

/// Labels the air in each box as one space; the first label of theirs.
pub(in crate::placement::spaces) fn mark(air: &Air, label: &mut [u32], boxes: &[Volume]) -> u32 {
    let named = label.iter().filter(|&&l| l != NONE);
    let first = named.max().map_or(0, |&l| l + 1);
    if boxes.is_empty() {
        return first;
    }
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_by(|&a, &b| boxes[a].size().total_cmp(&boxes[b].size()).then(a.cmp(&b)));
    let wide = air.columns.frame.cell * SIDE as f32;
    let blocks = label.chunks_mut(CELLS).enumerate();
    super::super::share(blocks.collect(), |(block, label): (usize, &mut [u32])| {
        let lo = air.centre(block * CELLS) - air.columns.frame.cell * 0.5;
        let near = |k: &&usize| {
            let (min, max) = boxes[**k].bounds();
            min.cmple(lo + wide).all() && max.cmpge(lo).all()
        };
        let near: Vec<usize> = order.iter().filter(near).copied().collect();
        if near.is_empty() {
            return;
        }
        for (k, l) in label.iter_mut().enumerate().filter(|l| *l.1 != NONE) {
            let at = air.centre(block * CELLS + k);
            if let Some(&own) = near.iter().find(|&&b| boxes[b].holds(at)) {
                *l = first + own as u32;
            }
        }
    });
    first
}
