use glam::Vec3;
use rusty_acoustics::net::{Node, Search};

use super::{Routes, Sees, STEP};

/// Points the listener's routes may start from.
const STARTS: usize = 8;

/// What the listener sees, and the shortest ways from there.
#[derive(Default)]
pub(super) struct Ear {
    at: Option<Vec3>,
    loads: u64,
    seen: Vec<Node>,
    sees: Sees,
    /// Of `seen`, those no shut door hides, which the search began at.
    starts: Vec<Node>,
    search: Search,
    searches: u64,
}

impl Ear {
    pub fn search(&self) -> &Search {
        &self.search
    }

    pub fn searches(&self) -> u64 {
        self.searches
    }
}

impl Routes {
    /// Searches from `listener`, unless the last search still tells.
    pub(super) fn listen(&mut self, listener: Vec3, reach: f32) {
        let here = listener + self.offset;
        let stays = self.ear.at.is_some_and(|at| at.distance(here) < STEP);
        let looks = !stays || self.ear.loads != self.net.loads();
        if looks {
            self.ear.at = Some(here);
            self.ear.loads = self.net.loads();
            self.ear.seen = self.seen_from(here, STARTS);
            self.ear.sees = Sees::already(&self.ear.seen);
        }
        let from = self.ear.at.unwrap_or(here);
        let starts = self.ear.seen.iter().copied();
        let starts: Vec<Node> = starts.filter(|&n| !self.is_shut(from, n)).collect();
        let ear = &mut self.ear;
        let search = &mut ear.search;
        let kept = !looks && starts == ear.starts && reach <= search.reach();
        if !kept || !search.holds(&self.net) {
            search.run(&self.net, here, &starts, reach);
            ear.starts = starts;
            ear.searches += 1;
        }
    }

    pub(super) fn ear_sees(&mut self, node: Node) -> bool {
        let Some(from) = self.ear.at else {
            return false;
        };
        let mut sees = std::mem::take(&mut self.ear.sees);
        let clear = sees.look(node, || self.is_clear(from, node));
        self.ear.sees = sees;
        clear && !self.is_shut(from, node)
    }

    pub(super) fn seen_from(&self, place: Vec3, most: usize) -> Vec<Node> {
        let Some(walls) = &self.walls else {
            return Vec::new();
        };
        let clear = |a: Vec3, b: Vec3| !walls(a - self.offset, b - self.offset);
        self.net.seen_from(place, most, &clear)
    }

    pub(super) fn is_clear(&self, place: Vec3, node: Node) -> bool {
        let at = self.net.at(node).zip(self.walls.as_ref());
        at.is_some_and(|(at, walls)| !walls(at - self.offset, place - self.offset))
    }

    pub(super) fn is_shut(&self, place: Vec3, node: Node) -> bool {
        let at = self.net.at(node);
        at.is_none_or(|at| self.net.is_shut_between(place, at))
    }
}
