use std::collections::BTreeMap;

use glam::Vec3;
use rusty_acoustics::net::{self, Node};
use rusty_acoustics::{gain, loss, Solid, LOSS_PER_METRE};

use super::Air;

/// A shut door muffles as a wall of no thickness, whatever it is made of: what moves is no wall.
const SHUT_DOOR: Solid = Solid {
    enter: 0.0,
    exit: 0.0,
    slant: 1.0,
    blocking: 1.0,
};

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
        let Air {
            net, offset, walls, ..
        } = self.air;
        if net.is_shut_between(at, place) {
            return false;
        }
        self.cast += 1;
        net::sees(at, place, &|a, b| !walls(a - offset, b - offset, own))
    }

    /// Of a sound, what reaches `at` straight through what [`Self::is_clear`] met. Never by the
    /// audio's settings, which a player may change.
    pub fn lets_through(&mut self, at: Vec3, place: Vec3, own: &[u32]) -> f32 {
        let Air { net, offset, .. } = self.air;
        self.cast += 1;
        let end = net::short_of(at, place);
        let mut solids = (self.air.solids)(at - offset, end - offset, own);
        if net.is_shut_between(at, place) {
            solids.push(SHUT_DOOR);
        }
        gain(loss(&mut solids, LOSS_PER_METRE))
    }

    fn seen_from(&mut self, place: &Place, most: usize) -> Vec<Node> {
        let Air {
            net, offset, walls, ..
        } = self.air;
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
