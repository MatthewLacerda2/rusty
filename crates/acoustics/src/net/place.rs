use glam::Vec3;

use super::{Clear, Net, Node};
use crate::SURFACE_CLEARANCE;

/// Rays spent on a place, the nearest points first.
const TRIES: usize = 32;
/// Metres a place may be past a zone's box and still be in it.
const SLACK: f32 = 0.5;

/// Whether `place` is seen from a point at `at`, which is in the open: a ray from inside a wall
/// would leave it unseen.
pub fn sees(at: Vec3, place: Vec3, clear: Clear) -> bool {
    at.distance(place) <= SURFACE_CLEARANCE || clear(at, short_of(at, place))
}

pub fn short_of(at: Vec3, place: Vec3) -> Vec3 {
    let way = place - at;
    let length = way.length();
    if length <= SURFACE_CLEARANCE {
        return at;
    }
    place - way * (SURFACE_CLEARANCE / length)
}

impl Net {
    /// Up to `most` of the nearest points with no wall before `place`, among those of the zones
    /// it can be in; none for a place in a wall or outside them all. Doors are not looked at.
    pub fn seen_from(&self, place: Vec3, most: usize, clear: Clear) -> Vec<Node> {
        let mut near: Vec<(f32, Node, Vec3)> = Vec::new();
        for piece in &self.pieces {
            for (zone, seats) in piece.paths.zones.iter().zip(&piece.zones) {
                let in_it =
                    place.cmpge(zone.min - SLACK).all() && place.cmple(zone.max + SLACK).all();
                let stamp = piece.stamp;
                let nodes = seats.nodes.iter().filter(|_| in_it);
                near.extend(nodes.map(|&at| {
                    let point = piece.at[at as usize];
                    (point.distance_squared(place), Node { stamp, at }, point)
                }));
            }
        }
        let order =
            |a: &(f32, Node, Vec3), b: &(f32, Node, Vec3)| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1));
        // Room for the points in an opening, which both its zones hold.
        if near.len() > 2 * TRIES {
            near.select_nth_unstable_by(2 * TRIES, order);
            near.truncate(2 * TRIES);
        }
        near.sort_unstable_by(order);
        near.dedup_by_key(|n| n.1);
        let tried = near.into_iter().take(TRIES);
        let seen = tried.filter(|&(_, _, at)| sees(at, place, clear));
        seen.map(|n| n.1).take(most).collect()
    }
}
