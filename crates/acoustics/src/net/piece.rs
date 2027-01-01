//! One scene's points and links, laid out for the search: a row of bits a point, one bit for
//! each other point of its zone.

use std::collections::BTreeMap;
use std::sync::Arc;

use glam::Vec3;

use crate::{Gate, SoundPaths};

/// A node's place in a zone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Home {
    pub zone: u32,
    pub seat: u32,
}

pub(super) struct Seats {
    /// Its nodes, by seat.
    pub nodes: Vec<u32>,
    /// Words of a row.
    pub words: usize,
    /// Its first word among the piece's zones.
    pub first: usize,
    pub stirred: u64,
    rows: Vec<u64>,
}

impl Seats {
    pub fn row(&self, seat: u32) -> &[u64] {
        &self.rows[seat as usize * self.words..][..self.words]
    }

    pub fn has(&self, a: u32, b: u32) -> bool {
        self.row(a)[b as usize / 64] >> (b % 64) & 1 == 1
    }

    pub fn set(&mut self, a: u32, b: u32, open: bool) {
        for (a, b) in [(a as usize, b as usize), (b as usize, a as usize)] {
            let word = &mut self.rows[a * self.words + b / 64];
            let bit = 1 << (b % 64);
            *word = if open { *word | bit } else { *word & !bit };
        }
    }
}

pub(super) struct Piece {
    pub stamp: u32,
    pub paths: Arc<SoundPaths>,
    pub at: Vec<Vec3>,
    /// Two for a point in an opening.
    pub homes: Vec<[Option<Home>; 2]>,
    pub zones: Vec<Seats>,
    /// Words of a bit for every seat.
    pub words: usize,
}

impl Piece {
    pub fn new(stamp: u32, clock: u64, paths: Arc<SoundPaths>) -> Self {
        let mut piece = Self {
            stamp,
            paths: Arc::clone(&paths),
            at: Vec::new(),
            homes: Vec::new(),
            zones: Vec::new(),
            words: 0,
        };
        let mut gates: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        for (zone, from) in (0..).zip(&paths.zones) {
            let words = from.points.len().div_ceil(64);
            let nodes: Vec<u32> = ((0..).zip(&from.points))
                .map(|(seat, point)| {
                    piece.seat(Home { zone, seat }, point.at, point.gate, &mut gates)
                })
                .collect();
            let mut seats = Seats {
                rows: vec![0; words * nodes.len()],
                nodes,
                words,
                first: piece.words,
                stirred: clock,
            };
            for &[a, b] in from.links.iter().map(|l| &l.points) {
                if a.max(b) < seats.nodes.len() as u32 {
                    seats.set(a, b, true);
                }
            }
            piece.words += words;
            piece.zones.push(seats);
        }
        piece
    }

    /// The node there: for a gate's second zone, the first one's.
    fn seat(
        &mut self,
        home: Home,
        at: Vec3,
        gate: Option<Gate>,
        gates: &mut BTreeMap<(u32, u32), u32>,
    ) -> u32 {
        let key = gate.map(|g| (g.opening, g.spot));
        let met = key.and_then(|k| gates.get(&k).copied());
        if let Some(node) = met {
            let homes = &mut self.homes[node as usize];
            if homes[1].is_none() {
                homes[1] = Some(home);
                return node;
            }
        }
        let node = self.at.len() as u32;
        self.at.push(at);
        self.homes.push([Some(home), None]);
        if let Some(key) = key {
            gates.entry(key).or_insert(node);
        }
        node
    }

    pub fn linked(&self, a: u32, b: u32) -> bool {
        let homes = |n: u32| self.homes.get(n as usize).into_iter().flatten().flatten();
        homes(a).any(|a| {
            let mut there = homes(b).filter(|b| b.zone == a.zone);
            there.any(|b| self.zones[a.zone as usize].has(a.seat, b.seat))
        })
    }
}
