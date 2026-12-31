//! A k-d tree matching `scan`, ties included: a sparse plain costs a dense level nothing.

use glam::Vec3;

use super::{Probe, BLEND_PROBES};

/// The blended probes and the next, whose distance fades the farthest one out.
pub const FOUND: usize = BLEND_PROBES + 1;

/// Below this many a scan is as fast.
const SCAN_BELOW: usize = 32;
const LEAF: usize = 8;
/// Halving 2³² probes stays under this.
const DEEP: usize = 64;

pub type Nearest = [(f32, usize); FOUND];

#[derive(Clone, Debug)]
pub struct ProbeIndex {
    /// Each low half follows its node.
    nodes: Vec<Node>,
    order: Vec<u32>,
    count: usize,
}

#[derive(Clone, Copy, Debug)]
struct Node {
    lo: Vec3,
    hi: Vec3,
    /// Its probes in `order`.
    start: u32,
    end: u32,
    /// Its high half, or 0 in a leaf.
    high: u32,
}

impl Node {
    /// Never over a probe's, rounding included.
    fn distance_squared(&self, at: Vec3) -> f32 {
        (self.lo - at)
            .max(at - self.hi)
            .max(Vec3::ZERO)
            .length_squared()
    }
}

impl ProbeIndex {
    pub fn build(probes: &[Probe]) -> Option<Self> {
        let finite = (probes.iter().enumerate()).filter(|(_, p)| p.position.is_finite());
        let mut order: Vec<u32> = finite.map(|(i, _)| i as u32).collect();
        if order.len() < SCAN_BELOW {
            return None;
        }
        let mut nodes = Vec::new();
        split(probes, &mut order, 0, &mut nodes);
        Some(Self {
            nodes,
            order,
            count: probes.len(),
        })
    }

    pub fn nearest(&self, probes: &[Probe], at: Vec3) -> Nearest {
        self.nearest_counted(probes, at).0
    }

    /// And the probes looked at.
    fn nearest_counted(&self, probes: &[Probe], at: Vec3) -> (Nearest, Option<usize>) {
        if self.count != probes.len() || !at.is_finite() {
            return (scan(probes, at), None);
        }
        let mut near = EMPTY;
        let mut looked = 0;
        let mut waiting = [(0.0f32, 0u32); DEEP];
        let mut left = 1;
        while left > 0 {
            left -= 1;
            let (mut from, mut k) = waiting[left];
            // One as far as the worst may hold a lower index.
            while from <= near[FOUND - 1].0 {
                let node = &self.nodes[k as usize];
                if node.high == 0 {
                    for &i in &self.order[node.start as usize..node.end as usize] {
                        let d = probes[i as usize].position.distance_squared(at);
                        offer(&mut near, d, i as usize);
                        looked += 1;
                    }
                    break;
                }
                let [a, b] =
                    [k + 1, node.high].map(|c| (self.nodes[c as usize].distance_squared(at), c));
                let (near_half, far_half) = if b.0 < a.0 { (b, a) } else { (a, b) };
                waiting[left] = far_half;
                left += 1;
                (from, k) = near_half;
            }
        }
        (near, Some(looked))
    }
}

fn split(probes: &[Probe], order: &mut [u32], start: usize, nodes: &mut Vec<Node>) {
    let at = |i: u32| probes[i as usize].position;
    let (lo, hi) = (order.iter()).fold((Vec3::MAX, Vec3::MIN), |(lo, hi), &i| {
        (lo.min(at(i)), hi.max(at(i)))
    });
    let own = nodes.len();
    nodes.push(Node {
        lo,
        hi,
        start: start as u32,
        end: (start + order.len()) as u32,
        high: 0,
    });
    if order.len() <= LEAF {
        return;
    }
    let axis = (hi - lo).max_position();
    let half = order.len() / 2;
    order.select_nth_unstable_by(half, |&a, &b| {
        at(a)[axis].total_cmp(&at(b)[axis]).then(a.cmp(&b))
    });
    let (low, high) = order.split_at_mut(half);
    split(probes, low, start, nodes);
    nodes[own].high = nodes.len() as u32;
    split(probes, high, start + half, nodes);
}

const EMPTY: Nearest = [(f32::INFINITY, usize::MAX); FOUND];

pub fn scan(probes: &[Probe], at: Vec3) -> Nearest {
    let mut near = EMPTY;
    for (i, p) in probes.iter().enumerate() {
        offer(&mut near, p.position.distance_squared(at), i);
    }
    near
}

fn offer(near: &mut Nearest, d: f32, i: usize) {
    let worst = near[FOUND - 1];
    if !d.is_finite() || !(d < worst.0 || (d == worst.0 && i < worst.1)) {
        return;
    }
    let mut at = FOUND - 1;
    while at > 0 && (d < near[at - 1].0 || (d == near[at - 1].0 && i < near[at - 1].1)) {
        near[at] = near[at - 1];
        at -= 1;
    }
    near[at] = (d, i);
}

#[cfg(test)]
#[path = "index_tests.rs"]
mod tests;
