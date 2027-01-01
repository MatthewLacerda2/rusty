//! The routes of every loaded scene as one net: its points and links, the scenes joined where
//! they touch, and the links a shut door closes. Every place is an authored one.

mod doors;
mod joins;
mod opening;
mod piece;
mod place;
mod route;
mod search;

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::Vec3;

use crate::SoundPaths;
use doors::Door;
use joins::{Join, Queue};
use piece::Piece;

pub use doors::DoorBox;
pub use place::{sees, short_of};
pub use route::{cut_end, cut_start, Route, Travelled};
pub use search::Search;

/// Whether no wall is between.
pub type Clear<'a> = &'a dyn Fn(Vec3, Vec3) -> bool;

/// A point of one loaded scene; it names nothing once that scene is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Node {
    stamp: u32,
    at: u32,
}

#[derive(Default)]
pub struct Net {
    /// By stamp, so in the order they came.
    pieces: Vec<Piece>,
    doors: BTreeMap<u32, Door>,
    joins: BTreeMap<Node, Vec<Join>>,
    queue: Queue,
    stamps: u32,
    clock: u64,
    loads: u64,
}

impl Net {
    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    /// Moves on with every change to what is linked.
    pub fn clock(&self) -> u64 {
        self.clock
    }

    /// Moves on when a scene comes or goes.
    pub fn loads(&self) -> u64 {
        self.loads
    }

    pub fn has(&self, paths: &Arc<SoundPaths>) -> bool {
        self.pieces.iter().any(|p| Arc::ptr_eq(&p.paths, paths))
    }

    /// Takes the scenes now loaded: one already here is left alone.
    pub fn follow(&mut self, loaded: &[&Arc<SoundPaths>]) {
        let gone: Vec<u32> = (self.pieces.iter())
            .filter(|p| !loaded.iter().any(|l| Arc::ptr_eq(l, &p.paths)))
            .map(|p| p.stamp)
            .collect();
        if !gone.is_empty() {
            self.drop_pieces(&gone);
        }
        for &paths in loaded {
            if !self.has(paths) {
                self.add(Arc::clone(paths));
            }
        }
    }

    fn add(&mut self, paths: Arc<SoundPaths>) {
        self.stamps += 1;
        self.clock += 1;
        self.loads += 1;
        let piece = Piece::new(self.stamps, self.clock, paths);
        self.queue.meet(&self.pieces, &piece);
        self.pieces.push(piece);
        self.hang_doors(self.stamps);
    }

    fn drop_pieces(&mut self, gone: &[u32]) {
        self.clock += 1;
        self.loads += 1;
        self.pieces.retain(|p| !gone.contains(&p.stamp));
        self.queue.forget(gone);
        let mut left = Vec::new();
        self.joins.retain(|node, joins| {
            let before = joins.len();
            joins.retain(|j| !gone.contains(&j.to.stamp));
            if joins.len() < before {
                left.push(*node);
            }
            !gone.contains(&node.stamp) && !joins.is_empty()
        });
        left.into_iter().for_each(|node| self.stir(node));
        for door in self.doors.values_mut() {
            door.crossed.retain(|c| !gone.contains(&c.stamp));
        }
    }

    pub fn at(&self, node: Node) -> Option<Vec3> {
        self.piece(node.stamp)?.at.get(node.at as usize).copied()
    }

    pub fn linked(&self, a: Node, b: Node) -> bool {
        let joined = || {
            let joins = self.joins.get(&a).into_iter().flatten();
            joins.into_iter().any(|j| j.to == b && !j.shut)
        };
        let piece = self.piece(a.stamp).filter(|_| a.stamp == b.stamp);
        piece.is_some_and(|p| p.linked(a.at, b.at)) || joined()
    }

    fn slot(&self, stamp: u32) -> Option<usize> {
        self.pieces.binary_search_by_key(&stamp, |p| p.stamp).ok()
    }

    fn piece(&self, stamp: u32) -> Option<&Piece> {
        self.pieces.get(self.slot(stamp)?)
    }

    /// Its zones changed: a search that reached them is out of date.
    fn stir(&mut self, node: Node) {
        let clock = self.clock;
        let Some(slot) = self.slot(node.stamp) else {
            return;
        };
        let piece = &mut self.pieces[slot];
        for home in piece.homes[node.at as usize].into_iter().flatten() {
            piece.zones[home.zone as usize].stirred = clock;
        }
    }
}

#[cfg(test)]
mod tests;
