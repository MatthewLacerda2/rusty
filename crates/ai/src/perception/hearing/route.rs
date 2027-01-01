use glam::Vec3;
use rusty_acoustics::net::{cut_end, cut_start, Route, Search};

use super::place::{Place, Rays};
use super::{lets_through, Answer};

/// Points a noise's routes may start from.
const STARTS: usize = 8;
/// Points a perceiver's may end at.
const ENDS: usize = 4;

/// A noise's search, and the work left to it this tick.
pub(super) struct Ask<'a> {
    pub search: &'a mut Search,
    pub searching: &'a mut bool,
    pub work: &'a mut usize,
}

impl Ask<'_> {
    /// Within `reach` by a clear line, else by the way round, else through the wall.
    pub fn hear(
        &mut self,
        rays: &mut Rays,
        from: &mut Place,
        to: &mut Place,
        reach: f32,
        furthest: impl FnOnce() -> f32,
    ) -> Answer {
        let straight = from.at.distance(to.at);
        if straight > reach {
            return Answer::Unheard;
        }
        let own: Vec<u32> = from.own.iter().chain(&to.own).copied().collect();
        if rays.is_clear(to.at, from.at, &own) {
            return Answer::Heard(None);
        }
        if !self.search(rays, from, furthest) {
            return Answer::Later;
        }
        match self.round(rays, from, to) {
            Some((round, via)) if round <= reach => Answer::Heard(via.map(|v| v - rays.air.offset)),
            _ if straight / lets_through() <= reach => Answer::Heard(None),
            _ => Answer::Unheard,
        }
    }

    /// Whether it is done. One whose scenes changed since begins again.
    fn search(
        &mut self,
        rays: &mut Rays,
        from: &mut Place,
        furthest: impl FnOnce() -> f32,
    ) -> bool {
        let net = rays.air.net;
        if !*self.searching || self.search.is_cut(net) {
            let starts = from.nearest(rays, STARTS);
            self.search.begin(net, from.at, &starts, furthest());
            *self.searching = true;
        }
        self.search.spend(net, self.work)
    }

    /// The shortest way as it sounds, its bends stretching it, and the last opening on it.
    fn round(
        &self,
        rays: &mut Rays,
        from: &mut Place,
        to: &mut Place,
    ) -> Option<(f32, Option<Vec3>)> {
        let net = rays.air.net;
        let ends = to.nearest(rays, ENDS);
        let mut best: Option<(f32, Option<Vec3>)> = None;
        for &end in &ends {
            let Some(way) = self.search.way_to(end) else {
                continue;
            };
            // By way of another of them, it is that one's.
            if way[..way.len() - 1].iter().any(|n| ends.contains(n)) {
                continue;
            }
            let mut nodes = way.clone();
            cut_start(&mut nodes, |n| from.sees(rays, n));
            cut_end(&mut nodes, |n| to.sees(rays, n));
            // A door may have shut since the search passed it.
            let begins = from.sees(rays, nodes[0]);
            let route = Route::new(net, nodes).filter(|r| begins && r.is_open(net));
            let Some(route) = route else { continue };
            let far = route.between(from.at, to.at).heard_as();
            if best.is_none_or(|b| far < b.0) {
                best = Some((far, net.last_opening(from.at, &way, to.at)));
            }
        }
        best
    }
}
