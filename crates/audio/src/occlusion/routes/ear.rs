use glam::Vec3;
use rusty_acoustics::net::{self, Node, Search};

use super::{Routes, Sees, STEP};

/// Points the listener's routes may start from.
const STARTS: usize = 8;
/// A tick's part of a search, as `Search::go_on` counts it.
const WORK: usize = 3000;
/// Metres from where a search began to where a voice may still start by it.
const BEHIND: f32 = 4.0 * STEP;
/// Of the last search's reach, so one far shot does not set every later one's.
const FORGET: f32 = 0.9;

#[derive(Default)]
pub(super) struct Ear {
    at: Option<Vec3>,
    loads: u64,
    seen: Vec<Node>,
    sees: Sees,
    /// Of `seen`, those no shut door hides, which the last search began at.
    starts: Vec<Node>,
    /// Looked again since a search began.
    moved: bool,
    search: Search,
    from: Vec3,
    next: Search,
    /// Where the next one began.
    making: Option<Vec3>,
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
    /// A tick's part of searching from `listener`, unless the last search still tells.
    pub(super) fn listen(&mut self, listener: Vec3, reach: f32) {
        let here = listener + self.offset;
        self.look(here);
        if self.ear.making.is_none() || self.ear.next.is_cut(&self.net.borrow()) {
            self.ear.making = None;
            self.begin(here, reach);
        }
        self.go_on(WORK);
    }

    /// A search is there when it returns.
    pub(super) fn listen_now(&mut self, listener: Vec3, reach: f32) {
        let here = listener + self.offset;
        self.look(here);
        let ear = &self.ear;
        let near = ear.searches > 0 && ear.from.distance(here) < BEHIND;
        let near = near && !ear.search.began_nowhere();
        if !near || ear.search.reach() < reach || !ear.search.holds(&self.net.borrow()) {
            self.begin(here, reach);
            self.go_on(usize::MAX);
        }
    }

    fn look(&mut self, here: Vec3) {
        let stays = self.ear.at.is_some_and(|at| at.distance(here) < STEP);
        let loads = self.net.borrow().loads();
        if !stays || self.ear.loads != loads {
            let seen = self.seen_from(here, STARTS, None);
            let ear = &mut self.ear;
            (ear.at, ear.loads, ear.moved) = (Some(here), loads, true);
            ear.sees = Sees::already(&seen);
            ear.seen = seen;
        }
    }

    fn begin(&mut self, here: Vec3, reach: f32) {
        let from = self.ear.at.unwrap_or(here);
        let starts = self.ear.seen.iter().copied();
        let starts: Vec<Node> = starts.filter(|&n| !self.is_shut(from, n)).collect();
        let (ear, net) = (&mut self.ear, &*self.net.borrow());
        let held = ear.search.reach();
        let kept = !ear.moved && starts == ear.starts && reach <= held;
        if kept && ear.search.holds(net) {
            return;
        }
        ear.next.begin(net, here, &starts, reach.max(held * FORGET));
        (ear.starts, ear.moved, ear.making) = (starts, false, Some(here));
    }

    fn go_on(&mut self, work: usize) {
        let ear = &mut self.ear;
        let Some(from) = ear.making else {
            return;
        };
        if ear.next.go_on(&self.net.borrow(), work) {
            std::mem::swap(&mut ear.search, &mut ear.next);
            (ear.from, ear.making) = (from, None);
            ear.searches += 1;
        }
    }

    pub(super) fn ear_sees(&mut self, node: Node) -> bool {
        let Some(from) = self.ear.at else {
            return false;
        };
        let mut sees = std::mem::take(&mut self.ear.sees);
        let clear = sees.look(node, || self.is_clear(from, node, None));
        self.ear.sees = sees;
        clear && !self.is_shut(from, node)
    }

    pub(super) fn seen_from(&self, place: Vec3, most: usize, of: Option<u32>) -> Vec<Node> {
        let Some(walls) = &self.walls else {
            return Vec::new();
        };
        let clear = |a: Vec3, b: Vec3| !walls(a - self.offset, b - self.offset, of);
        self.net.borrow().seen_from(place, most, &clear)
    }

    pub(super) fn is_clear(&self, place: Vec3, node: Node, of: Option<u32>) -> bool {
        let at = self.net.borrow().at(node).zip(self.walls.as_ref());
        at.is_some_and(|(at, walls)| {
            let clear = |a: Vec3, b: Vec3| !walls(a - self.offset, b - self.offset, of);
            net::sees(at, place, &clear)
        })
    }

    pub(super) fn is_shut(&self, place: Vec3, node: Node) -> bool {
        let net = self.net.borrow();
        let at = net.at(node);
        at.is_none_or(|at| net.is_shut_between(place, at))
    }
}
