//! Detour's `findPath`. A polygon is entered on a portal where the way on to the goal bends least
//! (or at the start, or a link's landing); a move costs its length times the crossed polygon's
//! area cost. A cheaper way in moves the entry point too.

use super::poly::{flat, PolyRef};
use super::pool::{Node, NodePool};
use super::{in_mask, NavigationGraph, ALL_AREAS, MIN_AREA_COST};
use glam::Vec3;
use std::collections::BinaryHeap;

/// Under the least area cost: never overestimates.
const H_SCALE: f32 = 0.999 * MIN_AREA_COST;

#[derive(Copy, Clone, PartialEq)]
pub(crate) struct NodeState {
    pub node: PolyRef,
    pub g: f32,
    pub f: f32,
}

impl Eq for NodeState {}

impl Ord for NodeState {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.f.total_cmp(&self.f).then(other.node.cmp(&self.node))
    }
}

impl PartialOrd for NodeState {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Detour's `maxNodes`.
pub const MAX_SEARCH_NODES: u32 = 65_536;

/// Resumed only on the pool it began on.
pub(crate) struct Search {
    open: BinaryHeap<NodeState>,
    closest: (f32, f32, PolyRef),
    goal: PolyRef,
    end: Vec3,
    mask: u32,
    expanded: u32,
    cap: u32,
    pub(crate) key: (u64, u64),
}

impl Search {
    pub(crate) fn capped(&self) -> bool {
        self.expanded >= self.cap
    }

    pub(crate) fn goal(&self) -> PolyRef {
        self.goal
    }
}

/// Landing polygon, cost, entry point.
pub(crate) type Step = (PolyRef, f32, Vec3);

impl NavigationGraph {
    pub fn get_next_path_step(&self, start: Vec3, target: Vec3) -> Vec3 {
        let path = self.calculate_path(start, target);
        path.corners.get(1).copied().unwrap_or(target)
    }

    /// A test hook: the corridor other crates' tests assert.
    pub fn path_between(&self, start: Vec3, target: Vec3) -> Option<Vec<PolyRef>> {
        let (from, to) = (self.snap(start)?, self.snap(target)?);
        let ends = ((from, start), (to, target));
        let (path, complete) = self.find_path_masked(ends.0, ends.1, ALL_AREAS);
        complete.then_some(path)
    }

    /// Unreachable or capped: ends nearest the goal (`PathPartial`).
    pub fn find_path_masked(
        &self,
        start: (PolyRef, Vec3),
        goal: (PolyRef, Vec3),
        mask: u32,
    ) -> (Vec<PolyRef>, bool) {
        let mut pool = NodePool::default();
        let mut search = self.begin_search(start, goal, mask, &mut pool);
        let mut unbounded = u32::MAX;
        let found = self.step_search(&mut search, &mut pool, &mut unbounded);
        found.expect("an unbounded budget runs the search to its end")
    }

    pub(crate) fn begin_search(
        &self,
        (start, from): (PolyRef, Vec3),
        (goal, to): (PolyRef, Vec3),
        mask: u32,
        pool: &mut NodePool,
    ) -> Search {
        pool.begin();
        let (from, end) = (self.point_on(start, from), self.point_on(goal, to));
        pool.set(
            start,
            Node {
                g: 0.0,
                from: None,
                pos: from,
            },
        );
        let h = flat(from, end) * H_SCALE;
        let mut open = BinaryHeap::new();
        open.push(NodeState {
            node: start,
            g: 0.0,
            f: h,
        });
        Search {
            open,
            closest: (f32::INFINITY, 0.0, start),
            goal,
            end,
            mask,
            expanded: 0,
            cap: self.search_cap(start, goal),
            key: self.query_key(),
        }
    }

    pub(crate) fn step_search(
        &self,
        search: &mut Search,
        pool: &mut NodePool,
        budget: &mut u32,
    ) -> Option<(Vec<PolyRef>, bool)> {
        let mut steps = Vec::new();
        while search.expanded < search.cap {
            if *budget == 0 {
                return None;
            }
            let Some(current) = search.open.pop() else {
                break;
            };
            let Some(node) = pool.get(current.node).filter(|n| current.g <= n.g) else {
                continue;
            };
            if current.node == search.goal {
                return Some((pool.corridor(search.goal), true));
            }
            let h = self
                .closest_on(current.node, search.end)
                .distance(search.end);
            let c = search.closest;
            if (h, current.g, current.node) < (c.0, c.1, c.2) {
                search.closest = (h, current.g, current.node);
            }
            steps.clear();
            self.poly_moves((current.node, node), search.mask, search.end, &mut steps);
            for &(next, g, pos) in &steps {
                let (g, h) = match next == search.goal {
                    true => (g + pos.distance(search.end) * self.cost_in(next), 0.0),
                    false => (g, flat(pos, search.end) * H_SCALE),
                };
                if g < pool.g(next) {
                    pool.set(
                        next,
                        Node {
                            g,
                            from: Some(current.node),
                            pos,
                        },
                    );
                    search.open.push(NodeState {
                        node: next,
                        g,
                        f: g + h,
                    });
                }
            }
            search.expanded += 1;
            *budget -= 1;
        }
        Some((pool.corridor(search.closest.2), false))
    }

    pub(crate) fn cost_in(&self, r: PolyRef) -> f32 {
        self.area_cost(self.poly_area(r))
    }

    /// Portals entered where the way to `toward` bends least.
    pub(crate) fn poly_moves(
        &self,
        (here, node): (PolyRef, Node),
        mask: u32,
        toward: Vec3,
        out: &mut Vec<Step>,
    ) {
        let cost = self.cost_in(here);
        for p in self.portals(here) {
            if Some(p.to) == node.from || !in_mask(mask, self.poly_area(p.to)) {
                continue;
            }
            let pos = p.entry(node.pos, toward);
            out.push((p.to, node.g + node.pos.distance(pos) * cost, pos));
        }
        for m in self.poly_link_moves(here) {
            if in_mask(mask, m.area) && in_mask(mask, self.poly_area(m.to)) {
                let g = node.g + node.pos.distance(m.start) * cost + m.cost;
                out.push((m.to, g, m.end));
            }
        }
    }
}
