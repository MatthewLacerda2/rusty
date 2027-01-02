//! What is left of a mesh, to ask how far a dropped point lies from it. Only what moves with the
//! same bone counts: the rest walks away.

use std::collections::BTreeMap;

use glam::Vec3;

use super::deviation::{distance_squared, Tree, Triangle};
use super::pieces::Pieces;
use super::source::Source;

/// And the bone it moves with.
pub(super) type Point = (Vec3, u32);

pub(super) struct Nearest {
    pub far: f32,
    pub piece: u32,
    triangle: [Vec3; 3],
}

impl Nearest {
    /// No point between `corners` lies farther than this from the mesh: one triangle is convex.
    pub fn covers(&self, corners: impl IntoIterator<Item = Vec3>) -> f32 {
        let far = corners
            .into_iter()
            .map(|c| distance_squared(c, &self.triangle));
        far.fold(0.0, f32::max).sqrt()
    }
}

pub(super) struct Cover {
    by_bone: BTreeMap<u32, Parts>,
}

impl Cover {
    pub fn of(source: &Source, pieces: &Pieces, level: &[Vec<u32>]) -> Self {
        let mut parts: BTreeMap<(u32, u32), Vec<Triangle>> = BTreeMap::new();
        for t in level.iter().flat_map(|run| run.chunks_exact(3)) {
            let t = [t[0], t[1], t[2]];
            let part = parts.entry((source.bone(&t), pieces.piece(&t)));
            part.or_default().push((source.corners(&t), t));
        }
        let mut by_bone: BTreeMap<u32, Vec<Part>> = BTreeMap::new();
        for ((bone, piece), triangles) in parts {
            let tree = Tree::of(triangles);
            by_bone.entry(bone).or_default().push(Part { piece, tree });
        }
        let parts = by_bone.into_iter().map(|(b, p)| (b, Parts::of(p)));
        Self {
            by_bone: parts.collect(),
        }
    }

    /// Of every piece but `own`.
    pub fn nearest(&self, (p, bone): Point, own: u32) -> Option<Nearest> {
        self.by_bone.get(&bone)?.nearest(p, own)
    }

    pub fn remove(&mut self, piece: u32) {
        self.by_bone.values_mut().for_each(|p| p.remove(piece));
    }
}

struct Part {
    piece: u32,
    tree: Tree,
}

/// A full binary tree of boxes: node `n` holds `2n` and `2n + 1`, and the leaves, from
/// `boxes.len() / 2` on, are the parts.
struct Parts {
    boxes: Vec<(Vec3, Vec3)>,
    parts: Vec<Part>,
    /// By piece.
    leaf: BTreeMap<u32, usize>,
}

/// Infinitely far from everything.
const EMPTY: (Vec3, Vec3) = (Vec3::INFINITY, Vec3::NEG_INFINITY);

impl Parts {
    fn of(mut parts: Vec<Part>) -> Self {
        arrange(&mut parts);
        let leaves = parts.len().next_power_of_two();
        let mut boxes = vec![EMPTY; leaves * 2];
        for (at, part) in parts.iter().enumerate() {
            boxes[leaves + at] = part.tree.bounds();
        }
        let leaf = parts.iter().enumerate();
        let leaf = leaf.map(|(at, part)| (part.piece, leaves + at)).collect();
        let mut out = Self { boxes, parts, leaf };
        (1..leaves).rev().for_each(|node| out.join(node));
        out
    }

    fn join(&mut self, node: usize) {
        let (a, b) = (self.boxes[node * 2], self.boxes[node * 2 + 1]);
        self.boxes[node] = (a.0.min(b.0), a.1.max(b.1));
    }

    fn remove(&mut self, piece: u32) {
        let Some(&(mut node)) = self.leaf.get(&piece) else {
            return;
        };
        self.boxes[node] = EMPTY;
        while node > 1 {
            node /= 2;
            self.join(node);
        }
    }

    fn nearest(&self, p: Vec3, own: u32) -> Option<Nearest> {
        let leaves = self.boxes.len() / 2;
        // Squared, until it is the answer.
        let mut best = f32::INFINITY;
        let mut found = None;
        let mut open = vec![(away(p, self.boxes[1]), 1)];
        while let Some((near, node)) = open.pop() {
            if near >= best {
                continue;
            }
            if node < leaves {
                let mut two = [node * 2, node * 2 + 1].map(|n| (away(p, self.boxes[n]), n));
                two.sort_by(|a, b| b.0.total_cmp(&a.0));
                open.extend(two);
                continue;
            }
            let Some(part) = self.parts.get(node - leaves).filter(|p| p.piece != own) else {
                continue;
            };
            if let Some((far, triangle)) = part.tree.nearest(p, best) {
                best = far;
                found = Some((part.piece, *triangle));
            }
        }
        found.map(|(piece, triangle)| Nearest {
            far: best.sqrt(),
            piece,
            triangle,
        })
    }
}

fn away(p: Vec3, (low, high): (Vec3, Vec3)) -> f32 {
    (low - p).max(p - high).max(Vec3::ZERO).length_squared()
}

fn arrange(parts: &mut [Part]) {
    if parts.len() < 3 {
        return;
    }
    let middle = |p: &Part| {
        let (low, high) = p.tree.bounds();
        (low + high) * 0.5
    };
    let (low, high) = parts
        .iter()
        .map(middle)
        .fold(EMPTY, |(low, high), m| (low.min(m), high.max(m)));
    let axis = (high - low).max_position();
    let half = parts.len().next_power_of_two() / 2;
    let along = |p: &Part| middle(p)[axis];
    parts.select_nth_unstable_by(half, |a, b| {
        let by_place = along(a).total_cmp(&along(b));
        by_place.then(a.piece.cmp(&b.piece))
    });
    let (left, right) = parts.split_at_mut(half);
    arrange(left);
    arrange(right);
}
