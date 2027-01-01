//! One [`Known`] entry per target, in a `BTreeMap` so every walk is in id order (determinism).

use std::collections::{BTreeMap, BTreeSet};

use glam::Vec3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sense {
    Sight,
    Hearing,
    Damage,
}

impl Sense {
    pub fn name(self) -> &'static str {
        match self {
            Sense::Sight => "sight",
            Sense::Hearing => "hearing",
            Sense::Damage => "damage",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Known {
    pub sense: Sense,
    pub position: Vec3,
    pub age: f32,
    pub sensed: bool,
    /// The noise's tag, or the damage type; empty for sight.
    pub tag: String,
    /// Dealt; 0 for another sense.
    pub amount: f64,
    /// The last opening a noise came round a wall by.
    pub via: Option<Vec3>,
    /// Reported since the last step, which then does not age it.
    pub fresh: bool,
}

impl Known {
    pub fn now(sense: Sense, position: Vec3) -> Self {
        Self {
            sense,
            position,
            age: 0.0,
            sensed: true,
            tag: String::new(),
            amount: 0.0,
            via: None,
            fresh: false,
        }
    }

    pub fn shift_origin(&mut self, by: Vec3) {
        self.position += by;
        if let Some(via) = &mut self.via {
            *via += by;
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    pub target: Option<u32>,
    pub info: Known,
    pub forgotten: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Memory {
    pub known: BTreeMap<u32, Known>,
    /// One the ray budget skips stays.
    pub in_sight: BTreeSet<u32>,
    /// Since the last dispatch, in the order raised.
    pub updates: Vec<Update>,
    /// Noises to be answered later, counted.
    asked: u64,
    /// The first since the target was last sensed or forgotten.
    awaited: BTreeMap<u32, u64>,
}

impl Memory {
    pub fn is_empty(&self) -> bool {
        self.known.is_empty()
            && self.in_sight.is_empty()
            && self.updates.is_empty()
            && self.awaited.is_empty()
    }

    /// The noise's number, for `is_latest`.
    pub fn ask(&mut self, target: u32) -> u64 {
        self.asked += 1;
        self.awaited.entry(target).or_insert(self.asked);
        self.asked
    }

    /// Whether `target` was neither sensed nor forgotten since noise `asked`.
    pub fn is_latest(&self, target: u32, asked: u64) -> bool {
        self.awaited.get(&target).is_some_and(|&a| a <= asked)
    }

    pub fn outdate(&mut self, target: u32) {
        self.awaited.remove(&target);
    }

    pub fn forget(&mut self, target: u32) {
        self.known.remove(&target);
        self.in_sight.remove(&target);
        self.outdate(target);
    }

    pub fn forget_all(&mut self) {
        self.known.clear();
        self.in_sight.clear();
        self.awaited.clear();
    }
}
