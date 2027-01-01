use glam::Vec3;
use rusty_acoustics::net::{cut_end, cut_start, Route, Search};

use super::place::{Place, Rays};
use super::Answer;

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
            _ if straight / rays.lets_through(to.at, from.at, &own) <= reach => Answer::Heard(None),
            _ => Answer::Unheard,
        }
    }

    /// Whether it is done. One whose scenes or doors changed since begins again.
    fn search(
        &mut self,
        rays: &mut Rays,
        from: &mut Place,
        furthest: impl FnOnce() -> f32,
    ) -> bool {
        let net = rays.air.net;
        if *self.searching && !self.search.is_cut(net) {
            if !self.search.spend(net, self.work) {
                return false;
            }
            if self.search.holds(net) {
                return true;
            }
        }
        let starts = from.nearest(rays, STARTS);
        self.search.begin(net, from.at, &starts, furthest());
        *self.searching = true;
        self.search.spend(net, self.work)
    }

    /// The shortest way, as far as it sounds, and the last opening on it.
    fn round(
        &self,
        rays: &mut Rays,
        from: &mut Place,
        to: &mut Place,
    ) -> Option<(f32, Option<Vec3>)> {
        let net = rays.air.net;
        let ends = to.nearest(rays, ENDS).into_iter();
        let ways = ends.filter_map(|end| Route::new(net, self.search.way_to(end)?));
        // No link of the net: the search does not know a door shut there.
        let open = ways.filter(|way| !is_shut(rays, from, way));
        let length = |way: &Route| way.between(from.at, to.at).length;
        // Before it is tightened: that casts rays.
        let way = open.min_by(|a, b| length(a).total_cmp(&length(b)))?;
        let mut nodes = way.nodes().to_vec();
        cut_start(&mut nodes, |n| from.sees(rays, n));
        cut_end(&mut nodes, |n| to.sees(rays, n));
        let far = Route::new(net, nodes)?.between(from.at, to.at).heard_as();
        Some((far, net.last_opening(from.at, way.nodes(), to.at)))
    }
}

fn is_shut(rays: &Rays, from: &Place, way: &Route) -> bool {
    rays.air.net.is_shut_between(from.at, way.points()[0])
}
