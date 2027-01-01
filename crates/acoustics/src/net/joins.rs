use std::collections::VecDeque;

use glam::Vec3;

use super::{Clear, Net, Node, Piece};
use crate::Zone;

/// Two zones of two scenes are joined at this many places.
const PLACES: usize = 3;
/// Rays spent on a pair of zones, the nearest points first.
const TRIES: usize = 16;
/// Metres: past it, no two points are linked.
const FAR: f32 = 100.0;
/// Metres between the boxes of two zones that touch.
const TOUCH: f32 = 1.0;

pub(super) struct Join {
    pub to: Node,
    pub shut: bool,
}

type ZoneAt = (u32, u32);

#[derive(Default)]
pub(super) struct Queue {
    pairs: VecDeque<[ZoneAt; 2]>,
    now: VecDeque<[Node; 2]>,
    made: usize,
}

impl Queue {
    pub fn is_done(&self) -> bool {
        self.pairs.is_empty() && self.now.is_empty()
    }

    pub fn meet(&mut self, here: &[Piece], new: &Piece) {
        for piece in here {
            for (a, za) in (0..).zip(&piece.paths.zones) {
                let met = (0..).zip(&new.paths.zones).filter(|(_, zb)| {
                    let (lo, hi) = (za.min - TOUCH, za.max + TOUCH);
                    lo.cmple(zb.max).all() && hi.cmpge(zb.min).all()
                });
                let pairs = met.map(|(b, _)| [(piece.stamp, a), (new.stamp, b)]);
                self.pairs.extend(pairs);
            }
        }
    }

    pub fn forget(&mut self, gone: &[u32]) {
        self.pairs
            .retain(|p| !p.iter().any(|z| gone.contains(&z.0)));
        self.now
            .retain(|p| !p.iter().any(|n| gone.contains(&n.stamp)));
    }
}

impl Net {
    /// Spends at most `rays` on joining the loaded scenes.
    pub fn join(&mut self, clear: Clear, mut rays: usize) {
        while rays > 0 && !self.queue.is_done() {
            let Some([a, b]) = self.queue.now.pop_front() else {
                let next = self.queue.pairs.pop_front();
                self.queue.now = next.map(|p| self.between(p)).unwrap_or_default();
                self.queue.made = 0;
                continue;
            };
            let Some((from, to)) = self.at(a).zip(self.at(b)) else {
                continue;
            };
            rays -= 1;
            if clear(from, to) {
                self.join_points(a, b, self.is_shut_between(from, to));
                self.queue.made += 1;
                if self.queue.made == PLACES {
                    self.queue.now.clear();
                }
            }
        }
    }

    fn join_points(&mut self, a: Node, b: Node, shut: bool) {
        let joins = self.joins.entry(a).or_default();
        if joins.iter().any(|j| j.to == b) {
            return;
        }
        joins.push(Join { to: b, shut });
        self.joins.entry(b).or_default().push(Join { to: a, shut });
        self.clock += 1;
        self.stir(a);
        self.stir(b);
    }

    /// Their nearest points, pair by pair.
    fn between(&self, [a, b]: [ZoneAt; 2]) -> VecDeque<[Node; 2]> {
        let zone = |(stamp, zone): ZoneAt| {
            let piece = self.piece(stamp)?;
            Some((piece, zone, piece.paths.zones.get(zone as usize)?))
        };
        let Some(((pa, za, a), (pb, zb, b))) = zone(a).zip(zone(b)) else {
            return VecDeque::new();
        };
        let (from, to) = (nearest(pa, za, b), nearest(pb, zb, a));
        let pairs = from.iter().flat_map(|a| to.iter().map(move |b| (a, b)));
        let mut pairs: Vec<(f32, [Node; 2])> = pairs
            .map(|(a, b)| (a.1.distance(b.1), [a.0, b.0]))
            .filter(|p| p.0 <= FAR)
            .collect();
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        pairs.into_iter().take(TRIES).map(|p| p.1).collect()
    }
}

/// The zone's points nearest another's box.
fn nearest(piece: &Piece, zone: u32, to: &Zone) -> Vec<(Node, Vec3)> {
    let far = |at: Vec3| at.distance_squared(at.clamp(to.min, to.max));
    let mut points: Vec<(Node, Vec3)> = (piece.zones[zone as usize].nodes.iter())
        .map(|&at| {
            let stamp = piece.stamp;
            (Node { stamp, at }, piece.at[at as usize])
        })
        .collect();
    points.sort_by(|a, b| far(a.1).total_cmp(&far(b.1)).then(a.0.cmp(&b.0)));
    points.truncate(TRIES);
    points
}
