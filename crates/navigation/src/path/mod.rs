//! Unity's NavMesh query set, answered on the navmesh rather than physics: "walkable", not "solid".
//! Every query is synchronous and a pure function of the baked graph, so it stays deterministic.

#[cfg(test)]
mod area_tests;
#[cfg(test)]
mod corner_tests;
#[cfg(test)]
mod floor_tests;
mod funnel;
mod sample;
mod shortcut;
#[cfg(test)]
mod tests;
mod trace;

use glam::Vec3;

pub use rusty_components::NavPathStatus;
pub use trace::NavRaycastHit;

use super::poly::PolyRef;
use super::{NavigationGraph, OffMeshLinkData, ALL_AREAS};

/// Unity's `NavMeshPath`; `corners` runs from the start to the end, both included.
#[derive(Clone, Debug, PartialEq)]
pub struct NavPath {
    pub status: NavPathStatus,
    pub corners: Vec<Vec3>,
    /// `(i, link)`: the leg from corner `i - 1` to corner `i` is `link`.
    pub links: Vec<(usize, OffMeshLinkData)>,
}

impl NavPath {
    pub fn invalid() -> Self {
        Self {
            status: NavPathStatus::Invalid,
            corners: Vec::new(),
            links: Vec::new(),
        }
    }
}

pub fn path_length(corners: &[Vec3]) -> f32 {
    corners.windows(2).map(|w| w[0].distance(w[1])).sum()
}

impl NavigationGraph {
    pub fn calculate_path(&self, from: Vec3, to: Vec3) -> NavPath {
        self.calculate_path_masked(from, to, ALL_AREAS)
    }

    pub fn calculate_path_masked(&self, from: Vec3, to: Vec3, mask: u32) -> NavPath {
        let (Some(start), Some(goal)) = (self.snap(from), self.snap(to)) else {
            return NavPath::invalid();
        };
        let (polys, complete) = self.find_path_masked((start, from), (goal, to), mask);
        self.route_path((from, to), &polys, complete, mask)
    }

    /// The path queue builds a sliced search's path with it too, so both kinds come out alike.
    /// A partial path ends at the point of its last polygon nearest the goal.
    pub(crate) fn route_path(
        &self,
        (from, to): (Vec3, Vec3),
        polys: &[PolyRef],
        complete: bool,
        mask: u32,
    ) -> NavPath {
        let (Some(&start), Some(&end)) = (polys.first(), polys.last()) else {
            return NavPath::invalid();
        };
        let first = self.point_on(start, from);
        let last = self.point_on(end, to);
        let shortened = self.shorten_corridor(polys, (first, last), mask);
        let polys = shortened.as_slice();
        let (corners, links) = self.pull_route(polys, (first, last), mask);
        NavPath {
            status: if complete {
                NavPathStatus::Complete
            } else {
                NavPathStatus::Partial
            },
            corners,
            links,
        }
    }
}
