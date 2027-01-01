use std::collections::BTreeMap;

use glam::Vec3;
use rusty_acoustics::net::{self, Node};

use super::Air;

/// Points looked for when a shut door hides some of the nearest.
const PAST_DOOR: usize = 32;

pub(super) struct Rays<'a> {
    pub air: Air<'a>,
    pub cast: usize,
}

impl<'a> Rays<'a> {
    pub fn new(air: Air<'a>) -> Self {
        Self { air, cast: 0 }
    }

    /// Whether neither a wall nor a shut door is between; `at` is in the open.
    pub fn is_clear(&mut self, at: Vec3, place: Vec3, own: &[u32]) -> bool {
        let Air { net, offset, walls } = self.air;
        if net.is_shut_between(at, place) {
            return false;
        }
        self.cast += 1;
        net::sees(at, place, &|a, b| !walls(a - offset, b - offset, own))
    }

    fn seen_from(&mut self, place: &Place, most: usize) -> Vec<Node> {
        let Air { net, offset, walls } = self.air;
        let cast = std::cell::Cell::new(0);
        let clear = |a: Vec3, b: Vec3| {
            cast.set(cast.get() + 1);
            !walls(a - offset, b - offset, &place.own)
        };
        let seen = net.seen_from(place.at, most, &clear);
        self.cast += cast.get();
        seen
    }
}

/// Where a noise or a perceiver is, and the points it sees.
pub(super) struct Place {
    /// Authored.
    pub at: Vec3,
    pub own: Vec<u32>,
    nearest: Option<Vec<Node>>,
    sees: BTreeMap<Node, bool>,
}

impl Place {
    pub fn new(at: Vec3, own: Vec<u32>) -> Self {
        Self {
            at,
            own,
            nearest: None,
            sees: BTreeMap::new(),
        }
    }

    /// Up to `most` of the nearest points it is heard from.
    pub fn nearest(&mut self, rays: &mut Rays, most: usize) -> Vec<Node> {
        if let Some(nearest) = &self.nearest {
            return nearest.clone();
        }
        let net = rays.air.net;
        let shut = |n: &Node| net.at(*n).is_none_or(|at| net.is_shut_between(self.at, at));
        let mut seen = rays.seen_from(self, most);
        if seen.iter().any(shut) {
            seen = rays.seen_from(self, PAST_DOOR);
            seen.retain(|n| !shut(n));
            seen.truncate(most);
        }
        self.sees.extend(seen.iter().map(|&n| (n, true)));
        self.nearest = Some(seen.clone());
        seen
    }

    pub fn sees(&mut self, rays: &mut Rays, node: Node) -> bool {
        if let Some(&sees) = self.sees.get(&node) {
            return sees;
        }
        let at = rays.air.net.at(node);
        let sees = at.is_some_and(|at| rays.is_clear(at, self.at, &self.own));
        self.sees.insert(node, sees);
        sees
    }
}
