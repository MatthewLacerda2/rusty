use glam::Vec3;

use super::{Net, Node};
use crate::BEND_LOSS;

/// Metres under which a stretch is too short to say which way it goes, so that walking over a
/// point never snaps its bend.
const SHORT: f32 = 0.5;

/// An open way between two places, by the points it turns at.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    nodes: Vec<Node>,
    points: Vec<Vec3>,
    /// First point to last.
    length: f32,
    turn: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Travelled {
    /// Metres.
    pub length: f32,
    /// Radians, every bend's angle summed.
    pub turn: f32,
}

impl Route {
    pub fn new(net: &Net, nodes: Vec<Node>) -> Option<Self> {
        let points: Option<Vec<Vec3>> = nodes.iter().map(|&n| net.at(n)).collect();
        let points = points.filter(|p| !p.is_empty())?;
        Some(Self {
            nodes,
            length: points.windows(2).map(|p| p[0].distance(p[1])).sum(),
            turn: points.windows(3).map(|p| bend(p[0], p[1], p[2])).sum(),
            points,
        })
    }

    pub fn nodes(&self) -> &[Node] {
        &self.nodes
    }

    pub fn points(&self) -> &[Vec3] {
        &self.points
    }

    /// Whether no door closed it and every scene it goes through is still loaded.
    pub fn is_open(&self, net: &Net) -> bool {
        self.nodes.iter().all(|&n| net.at(n).is_some())
            && self.nodes.windows(2).all(|n| net.linked(n[0], n[1]))
    }

    /// The whole way `from` one place, by its points, `to` another.
    pub fn between(&self, from: Vec3, to: Vec3) -> Travelled {
        let p = &self.points;
        let last = p.len() - 1;
        let turn = match last {
            0 => bend(from, p[0], to),
            _ => bend(from, p[0], p[1]) + bend(p[last - 1], p[last], to),
        };
        Travelled {
            length: from.distance(p[0]) + self.length + p[last].distance(to),
            turn: self.turn + turn,
        }
    }
}

impl Travelled {
    pub fn heard_as(&self) -> f32 {
        let lost = BEND_LOSS * self.turn / std::f32::consts::PI;
        self.length * 10.0_f32.powf(lost / 20.0)
    }
}

/// Drops the first points, as far as where it starts sees past them.
pub fn cut_start(nodes: &mut Vec<Node>, mut sees: impl FnMut(Node) -> bool) {
    let past = (1..nodes.len()).take_while(|&k| sees(nodes[k])).count();
    nodes.drain(..past);
}

/// Drops the last points, as far as where it ends sees past them.
pub fn cut_end(nodes: &mut Vec<Node>, mut sees: impl FnMut(Node) -> bool) {
    while nodes.len() > 1 && sees(nodes[nodes.len() - 2]) {
        nodes.pop();
    }
}

fn bend(a: Vec3, b: Vec3, c: Vec3) -> f32 {
    let (into, out) = (b - a, c - b);
    let (i, o) = (into.length(), out.length());
    if i.min(o) <= f32::EPSILON {
        return 0.0;
    }
    let angle = (into.dot(out) / (i * o)).clamp(-1.0, 1.0).acos();
    angle * (i.min(o) / SHORT).min(1.0)
}
