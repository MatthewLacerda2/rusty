//! How far a level strays from the full mesh: `meshopt`'s error has the normals' and UVs' in it.

use glam::Vec3;

use super::source::Source;

const LEAF: usize = 4;

/// The farthest any vertex of `full` lies from the surface of `level` and the most its normal
/// turns there, `least` at the least.
pub(super) fn of(source: &Source, full: &[u32], level: &[u32], least: (f32, f32)) -> (f32, f32) {
    let at = |i: u32| Vec3::from(source.positions[i as usize]);
    let mut todo = vec![false; source.welded.len()];
    for &i in full {
        todo[source.welded[i as usize] as usize] = true;
    }
    for &i in level {
        todo[source.welded[i as usize] as usize] = false;
    }
    let triangles = level
        .chunks_exact(3)
        .map(|t| ([at(t[0]), at(t[1]), at(t[2])], [t[0], t[1], t[2]]));
    let tree = Tree::of(triangles.collect());
    let mut worst = least.0 * least.0;
    for (i, _) in todo.iter().enumerate().filter(|(_, &t)| t) {
        worst = tree.farther(at(i as u32), worst);
    }
    (
        worst.sqrt().max(least.0),
        super::turn::of(source, &tree, (full, &todo), least.1),
    )
}

struct Node {
    low: Vec3,
    high: Vec3,
    /// A leaf's triangles; else its two children are `first` and `first + 1`, and `count` is 0.
    first: usize,
    count: usize,
}

pub(super) struct Tree {
    nodes: Vec<Node>,
    triangles: Vec<Triangle>,
}

/// Its corners, and their vertices.
pub(super) type Triangle = ([Vec3; 3], [u32; 3]);

impl Tree {
    pub fn of(mut triangles: Vec<Triangle>) -> Self {
        let mut nodes = vec![leaf(&triangles, 0)];
        let mut next = 0;
        while let Some(&Node {
            low,
            high,
            first,
            count,
        }) = nodes.get(next)
        {
            if count > LEAF {
                let side = high - low;
                let axis = (0..3).fold(0, |a, k| if side[k] > side[a] { k } else { a });
                let middle = |(t, _): &Triangle| t[0][axis] + t[1][axis] + t[2][axis];
                let part = &mut triangles[first..first + count];
                let half = count / 2;
                part.select_nth_unstable_by(half, |a, b| middle(a).total_cmp(&middle(b)));
                let (left, right) = part.split_at(half);
                let (left, right) = (leaf(left, first), leaf(right, first + half));
                (nodes[next].first, nodes[next].count) = (nodes.len(), 0);
                nodes.extend([left, right]);
            }
            next += 1;
        }
        Self { nodes, triangles }
    }

    /// The square of `p`'s distance where that is past `worst`, else `worst`: the walk stops at
    /// the first triangle nearer than it.
    pub fn farther(&self, p: Vec3, worst: f32) -> f32 {
        let mut best = f32::MAX;
        let mut open = vec![(0.0, 0)];
        while let Some((near, at)) = open.pop() {
            if near >= best {
                continue;
            }
            let node = &self.nodes[at];
            for (t, _) in &self.triangles[node.first..][..node.count] {
                best = best.min(distance_squared(p, t));
            }
            if best <= worst {
                return worst;
            }
            if node.count == 0 {
                let mut two = [node.first, node.first + 1].map(|c| (self.nodes[c].distance(p), c));
                two.sort_by(|a, b| b.0.total_cmp(&a.0));
                open.extend(two);
            }
        }
        best
    }

    /// The nearest triangle, if nearer than `under`; both distances squared.
    pub fn nearest(&self, p: Vec3, under: f32) -> Option<(f32, &[Vec3; 3])> {
        let (mut best, mut found) = (under, None);
        let mut open = vec![(0.0, 0)];
        while let Some((near, at)) = open.pop() {
            if near >= best {
                continue;
            }
            let node = &self.nodes[at];
            for (t, _) in &self.triangles[node.first..][..node.count] {
                let far = distance_squared(p, t);
                if far < best {
                    (best, found) = (far, Some(t));
                }
            }
            if node.count == 0 {
                let mut two = [node.first, node.first + 1].map(|c| (self.nodes[c].distance(p), c));
                two.sort_by(|a, b| b.0.total_cmp(&a.0));
                open.extend(two);
            }
        }
        found.map(|t| (best, t))
    }

    pub fn bounds(&self) -> (Vec3, Vec3) {
        (self.nodes[0].low, self.nodes[0].high)
    }

    pub fn span(&self) -> f32 {
        self.nodes[0].low.distance(self.nodes[0].high)
    }

    /// `reach`: a distance squared.
    pub fn near(&self, p: Vec3, reach: f32, mut each: impl FnMut(&Triangle)) {
        let mut open = vec![0];
        while let Some(at) = open.pop() {
            let node = &self.nodes[at];
            if node.distance(p) > reach {
                continue;
            }
            let own = self.triangles[node.first..][..node.count].iter();
            own.filter(|(t, _)| distance_squared(p, t) <= reach)
                .for_each(&mut each);
            if node.count == 0 {
                open.extend([node.first, node.first + 1]);
            }
        }
    }
}

impl Node {
    fn distance(&self, p: Vec3) -> f32 {
        p.distance_squared(p.clamp(self.low, self.high))
    }
}

fn leaf(triangles: &[Triangle], first: usize) -> Node {
    let corners = || triangles.iter().flat_map(|(t, _)| t);
    Node {
        low: corners().fold(Vec3::MAX, |a, &b| a.min(b)),
        high: corners().fold(Vec3::MIN, |a, &b| a.max(b)),
        first,
        count: triangles.len(),
    }
}

pub(super) fn distance_squared(p: Vec3, &[a, b, c]: &[Vec3; 3]) -> f32 {
    let normal = (b - a).cross(c - a);
    let sides = [(a, b), (b, c), (c, a)];
    let inside = |(s, e): (Vec3, Vec3)| (e - s).cross(p - s).dot(normal) >= 0.0;
    let long = normal.length_squared();
    if long.is_normal() && sides.into_iter().all(inside) {
        let off = (p - a).dot(normal);
        return off * off / long;
    }
    let to_side = |(s, e): (Vec3, Vec3)| {
        let along = (p - s).dot(e - s) / (e - s).length_squared();
        let along = if along.is_finite() { along } else { 0.0 };
        p.distance_squared(s + (e - s) * along.clamp(0.0, 1.0))
    };
    sides.into_iter().map(to_side).fold(f32::MAX, f32::min)
}
