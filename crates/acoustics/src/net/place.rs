use glam::Vec3;

use super::{Clear, Net, Node};

/// Rays spent on a place, the nearest points first.
const TRIES: usize = 32;
/// Metres a place may be past a zone's box and still be in it.
const SLACK: f32 = 0.5;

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
        // From the point, which is in the open: a ray from inside a wall would leave it unseen.
        let seen = tried.filter(|&(_, _, at)| clear(at, place));
        seen.map(|n| n.1).take(most).collect()
    }
}
