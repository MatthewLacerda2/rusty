//! A held search keeps its own pool. A rebake that changed no polygon it reached, start and goals
//! included, leaves it going; any other restarts it.

use std::collections::BinaryHeap;

use glam::Vec3;

use super::goals::Goals;
use crate::astar::{NodeState, Step};
use crate::poly::PolyRef;
use crate::pool::{Node, NodePool};
use crate::NavigationGraph;

#[derive(Clone, Default)]
pub(super) struct Ask {
    start: Vec3,
    pub(super) goals: Vec<Vec3>,
    max_length: f32,
    mask: u32,
}

#[derive(Default)]
pub struct FloodSearch {
    pub(super) cost: NodePool,
    open: BinaryHeap<NodeState>,
    moves: Vec<Step>,
    pub(super) ask: Ask,
    pub(super) goals: Goals,
    from: Option<PolyRef>,
    bound: f32,
    pub(super) reached: usize,
    key: (u64, u64),
    done: bool,
}

impl FloodSearch {
    /// A floating-origin shift restarts it.
    pub fn shift_origin(&mut self, by: Vec3) {
        self.ask.start += by;
        self.ask.goals.iter_mut().for_each(|g| *g += by);
        self.key = (u64::MAX, u64::MAX);
    }

    /// Metres, area costs weighed in: into `p`'s polygon, then straight to `p`.
    pub fn length_to(&self, nav: &NavigationGraph, p: Vec3) -> Option<f32> {
        let r = nav.snap(p)?;
        let node = self.cost.get(r).filter(|_| self.key == nav.query_key())?;
        let g = node.g + node.pos.distance(nav.point_on(r, p)) * nav.cost_in(r);
        (g <= self.bound).then_some(g)
    }

    fn tiles(&self) -> std::collections::BTreeSet<crate::TileKey> {
        let mut t = self.cost.tiles();
        t.extend(self.goals.tiles());
        t
    }
}

impl NavigationGraph {
    pub fn begin_flood(
        &self,
        search: &mut FloodSearch,
        start: Vec3,
        goals: &[Vec3],
        max_length: f32,
        mask: u32,
    ) {
        search.ask = Ask {
            start,
            goals: goals.to_vec(),
            max_length,
            mask,
        };
        self.restart_flood(search);
    }

    fn restart_flood(&self, s: &mut FloodSearch) {
        s.key = self.query_key();
        s.cost.begin();
        s.open.clear();
        s.reached = 0;
        s.bound = s.ask.max_length.max(0.0);
        s.from = self.snap(s.ask.start);
        let Some(from) = s.from else {
            (s.done, s.goals) = (true, Goals::default());
            return;
        };
        let pos = self.point_on(from, s.ask.start);
        s.goals = Goals::new(self, from, &s.ask.goals, s.bound);
        (s.done, s.reached) = (false, 1);
        s.cost.set(
            from,
            Node {
                g: 0.0,
                from: None,
                pos,
            },
        );
        if !s.goals.done() {
            let f = s.goals.h(pos);
            s.open.push(NodeState {
                node: from,
                g: 0.0,
                f,
            });
        }
    }

    /// Whether the flood is done.
    pub fn step_flood(&self, search: &mut FloodSearch, budget: &mut u32) -> bool {
        if search.key != self.query_key() {
            let carried = !search.done && self.untouched(search.key, &search.tiles());
            match carried {
                true => search.key = self.query_key(),
                false => self.restart_flood(search),
            }
        }
        let s = search;
        let mask = s.ask.mask;
        while !s.done && *budget > 0 {
            let Some(here) = s.open.pop() else {
                s.done = true;
                break;
            };
            let Some(node) = s.cost.get(here.node).filter(|n| here.g <= n.g) else {
                continue;
            };
            *budget -= 1;
            s.goals.settle(here.node);
            if s.goals.done() {
                s.done = true;
                break;
            }
            s.moves.clear();
            self.poly_moves((here.node, node), mask, node.pos, &mut s.moves);
            for &(next, g, pos) in &s.moves {
                let best = s.cost.g(next);
                if g >= best || g > s.bound {
                    continue;
                }
                let f = g + s.goals.h(pos);
                if f <= s.bound {
                    s.reached += usize::from(best == f32::INFINITY);
                    s.cost.set(
                        next,
                        Node {
                            g,
                            from: Some(here.node),
                            pos,
                        },
                    );
                    s.open.push(NodeState { node: next, g, f });
                }
            }
        }
        if s.open.is_empty() {
            s.done = true;
        }
        s.done
    }
}
