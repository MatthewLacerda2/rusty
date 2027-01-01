use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

use glam::Vec3;

use super::piece::Piece;
use super::{Net, Node};

/// What a point is reached from when that is the place itself.
const START: Node = Node {
    stamp: u32::MAX,
    at: u32::MAX,
};

/// Work of queueing a point, in links looked along.
const QUEUE: usize = 8;

#[derive(Default)]
pub struct Search {
    clock: u64,
    reach: f32,
    lands: Vec<Land>,
    heap: Heap,
    loads: u64,
    cut: bool,
}

#[derive(Default)]
struct Land {
    stamp: u32,
    length: Vec<f32>,
    from: Vec<Node>,
    /// A bit for each seat.
    settled: Vec<u64>,
    zones: Vec<bool>,
}

impl Land {
    fn clear(&mut self, piece: &Piece) {
        fn fill<T: Clone>(list: &mut Vec<T>, n: usize, with: T) {
            list.clear();
            list.resize(n, with);
        }
        self.stamp = piece.stamp;
        fill(&mut self.length, piece.at.len(), f32::INFINITY);
        fill(&mut self.from, piece.at.len(), START);
        fill(&mut self.settled, piece.words, 0);
        fill(&mut self.zones, piece.zones.len(), false);
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Open {
    length: f32,
    slot: usize,
    at: u32,
}

impl Eq for Open {}

impl PartialOrd for Open {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Open {
    fn cmp(&self, other: &Self) -> Ordering {
        let length = self.length.total_cmp(&other.length);
        length.then((self.slot, self.at).cmp(&(other.slot, other.at)))
    }
}

type Heap = BinaryHeap<Reverse<Open>>;

impl Search {
    /// Metres.
    pub fn reach(&self) -> f32 {
        self.reach
    }

    /// Whether nothing it went through has changed since.
    pub fn holds(&self, net: &Net) -> bool {
        self.heap.is_empty()
            && !self.cut
            && self.lands.iter().all(|land| {
                let mut reached = (0..land.zones.len()).filter(|&z| land.zones[z]).peekable();
                reached.peek().is_none()
                    || net
                        .piece(land.stamp)
                        .is_some_and(|piece| reached.all(|z| piece.zones[z].stirred <= self.clock))
            })
    }

    pub fn began_nowhere(&self) -> bool {
        !self.lands.iter().any(|land| land.zones.contains(&true))
    }

    pub fn is_cut(&self, net: &Net) -> bool {
        self.loads != net.loads
    }

    /// From `place`, which sees `seen`; `go_on` then does it.
    pub fn begin(&mut self, net: &Net, place: Vec3, seen: &[Node], reach: f32) {
        (self.clock, self.loads) = (net.clock, net.loads);
        (self.reach, self.cut) = (reach, false);
        self.lands.resize_with(net.pieces.len(), Land::default);
        for (land, piece) in self.lands.iter_mut().zip(&net.pieces) {
            land.clear(piece);
        }
        self.heap.clear();
        for &node in seen {
            if let Some((slot, at)) = net.slot(node.stamp).zip(net.at(node)) {
                self.offer(slot, node.at, at.distance(place), START);
            }
        }
    }

    /// Does about `work`, a link looked along being 1; whether it is done. A scene that came or
    /// went ends it, never to hold.
    pub fn go_on(&mut self, net: &Net, mut work: usize) -> bool {
        self.spend(net, &mut work)
    }

    /// `go_on`, off `work`.
    pub fn spend(&mut self, net: &Net, work: &mut usize) -> bool {
        if !self.heap.is_empty() && self.is_cut(net) {
            self.heap.clear();
            self.cut = true;
        }
        while let Some(Reverse(open)) = self.heap.pop() {
            let stands = open.length <= self.lands[open.slot].length[open.at as usize];
            let took = if stands {
                self.settle(net, open)
            } else {
                QUEUE
            };
            *work = work.saturating_sub(took);
            if *work == 0 {
                break;
            }
        }
        self.heap.is_empty()
    }

    fn offer(&mut self, slot: usize, at: u32, length: f32, from: Node) {
        let land = &mut self.lands[slot];
        if length <= self.reach && length < land.length[at as usize] {
            land.length[at as usize] = length;
            land.from[at as usize] = from;
            self.heap.push(Reverse(Open { length, slot, at }));
        }
    }

    fn settle(&mut self, net: &Net, open: Open) -> usize {
        let queued = self.heap.len();
        let mut looked = 1;
        let piece = &net.pieces[open.slot];
        let stamp = piece.stamp;
        let node = Node { stamp, at: open.at };
        let here = piece.at[open.at as usize];
        let from = self.lands[open.slot].from[open.at as usize];
        let before = (from.stamp == stamp).then(|| piece.homes[from.at as usize]);
        for home in piece.homes[open.at as usize].into_iter().flatten() {
            let zone = &piece.zones[home.zone as usize];
            let land = &mut self.lands[open.slot];
            land.zones[home.zone as usize] = true;
            land.settled[zone.first + home.seat as usize / 64] |= 1 << (home.seat % 64);
            let mut before = before.iter().flatten().flatten();
            // What the point before sees too is nearer straight from there.
            let skip = before.find(|b| b.zone == home.zone);
            let skip = skip.map(|b| zone.row(b.seat));
            for (word, &row) in zone.row(home.seat).iter().enumerate() {
                let settled = self.lands[open.slot].settled[zone.first + word];
                let mut left = row & !settled & !skip.map_or(0, |s| s[word]);
                looked += left.count_ones() as usize;
                while left != 0 {
                    let to = zone.nodes[word * 64 + left.trailing_zeros() as usize];
                    left &= left - 1;
                    let length = open.length + here.distance(piece.at[to as usize]);
                    self.offer(open.slot, to, length, node);
                }
            }
        }
        for join in net
            .joins
            .get(&node)
            .into_iter()
            .flatten()
            .filter(|j| !j.shut)
        {
            if let Some((slot, at)) = net.slot(join.to.stamp).zip(net.at(join.to)) {
                let length = open.length + here.distance(at);
                self.offer(slot, join.to.at, length, node);
            }
        }
        looked + QUEUE * (self.heap.len() - queued)
    }

    /// The points from the place to `node`, both the first seen and `node` included; `None`
    /// out of reach.
    pub fn way_to(&self, node: Node) -> Option<Vec<Node>> {
        let mut way = Vec::new();
        let mut at = node;
        while at != START {
            let land = self.lands.binary_search_by_key(&at.stamp, |l| l.stamp).ok();
            let land = &self.lands[land?];
            if !land.length.get(at.at as usize)?.is_finite() {
                return None;
            }
            way.push(at);
            at = land.from[at.at as usize];
        }
        way.reverse();
        Some(way)
    }
}
