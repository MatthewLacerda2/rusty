//! `GpuOcclusionCulling::Auto`, by camera. It reads counts, never a clock, and each on a fixed
//! frame: two runs of one path cull the same frames.

mod plan;

use glam::Mat4;

use super::counters::Triangles;
use crate::draw::batch::OpaqueBatches;
use crate::motion::HistoryKey;
use rusty_core::frame_stats::CullWhy;

/// Triangles a frame, every opaque pass counted (`docs/api/Lighting.md`, *Auto*).
pub(crate) const PAYS: Pays = Pays {
    turn_on: Bar {
        saved: 1_500_000,
        percent: 40,
        of_share: 300_000,
    },
    stay_on: Bar {
        saved: 1_000_000,
        percent: 30,
        of_share: 240_000,
    },
};
const _: () = {
    let (on, off) = (PAYS.turn_on, PAYS.stay_on);
    assert!(off.saved < on.saved && off.percent < on.percent && off.of_share < on.of_share);
};

/// Frames between two trials.
pub(super) const RETRY: u32 = 120;

/// Frames from a cull to its counts: more than a window keeps in flight.
pub(super) const ANSWER: u32 = 3;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Pays {
    pub(crate) turn_on: Bar,
    pub(crate) stay_on: Bar,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Bar {
    pub(crate) saved: u64,
    pub(crate) percent: u64,
    /// The fewest saved a share counts from.
    pub(crate) of_share: u64,
}

impl Bar {
    fn met(self, saved: u64, whole: u64) -> bool {
        let share = saved >= self.of_share && saved * 100 >= whole * self.percent;
        saved >= self.saved || share
    }

    /// Fewer triangles can never meet it.
    fn least(self) -> u64 {
        self.saved.min(self.of_share)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Load {
    pub(super) triangles: u64,
    /// Past the instance floor.
    pub(super) enough: bool,
}

#[derive(Default)]
pub(crate) struct AutoCull {
    key: Option<HistoryKey>,
    pub(super) on: bool,
    /// Last frame's.
    load: Option<Load>,
    eye: Mat4,
    /// What the last trial saw; `None`: one is due.
    tried: Option<(Mat4, u64)>,
    since: u32,
    /// The read's age, and its frame's triangles unculled.
    asked: Option<(u32, u64)>,
    pub(super) saved: Option<u64>,
}

impl AutoCull {
    /// Whether the view jumped.
    pub(super) fn arrive(&mut self, key: HistoryKey) -> bool {
        let Some(last) = self.key.replace(key) else {
            return false;
        };
        if key.continues(&last) {
            return false;
        }
        if self.on && (key.scene, key.base) == (last.scene, last.base) {
            self.asked = None;
        } else {
            *self = Self {
                key: Some(key),
                ..Self::default()
            };
        }
        true
    }

    pub(super) fn answers(&mut self) -> bool {
        self.asked.as_mut().is_some_and(|(age, _)| {
            *age += 1;
            *age >= ANSWER
        })
    }

    /// `None`: the read failed.
    pub(super) fn judge(&mut self, drawn: Option<Triangles>, pays: Pays) {
        let Some(((_, whole), drawn)) = self.asked.take().zip(drawn) else {
            return;
        };
        let saved = whole.saturating_sub(drawn.last + drawn.depth);
        self.saved = Some(saved);
        match self.on {
            true if !pays.stay_on.met(saved, whole) => self.turn_off(Some((self.eye, whole))),
            true => {}
            false => self.on = pays.turn_on.met(saved, whole),
        }
    }

    pub(super) fn choose(&mut self, eye: Mat4, pays: Pays) -> CullWhy {
        self.eye = eye;
        self.since = self.since.saturating_add(1);
        let Some(load) = self.load else {
            return CullWhy::FirstFrame;
        };
        let bar = if self.on { pays.stay_on } else { pays.turn_on };
        let few = match (load.enough, load.triangles >= bar.least()) {
            (false, _) => Some(CullWhy::FewObjects),
            (true, false) => Some(CullWhy::FewTriangles),
            (true, true) => None,
        };
        if let Some(why) = few {
            if self.on {
                self.turn_off(None);
            }
            return why;
        }
        let due = self.tried.is_none_or(|(at, triangles)| {
            self.since >= RETRY && (at, triangles) != (eye, load.triangles)
        });
        match (self.on, self.asked.is_some(), due) {
            (true, ..) => CullWhy::HidesEnough,
            (false, true, _) => CullWhy::AwaitingTrial,
            (false, false, true) => CullWhy::Trial,
            (false, false, false) => CullWhy::HidesLittle,
        }
    }

    pub(super) fn drew(&mut self, load: Load) {
        self.load = Some(load);
    }

    pub(super) fn ask(&mut self, whole: u64) {
        self.asked = Some((0, whole));
        if !self.on {
            (self.tried, self.since) = (Some((self.eye, whole)), 0);
        }
    }

    fn turn_off(&mut self, failed_in: Option<(Mat4, u64)>) {
        (self.on, self.asked) = (false, None);
        (self.tried, self.since) = (failed_in, 0);
    }
}

/// `prepass`: one runs regardless.
pub(super) fn whole(batches: &OpaqueBatches, prepass: bool) -> u64 {
    let of = |b: &crate::draw::batch::DrawBatch| {
        let passes = 1 + u64::from(prepass && b.key.in_prepass());
        passes * u64::from(b.key.indices.len() / 3) * b.instances.len() as u64
    };
    batches.iter().map(of).sum()
}

#[cfg(test)]
mod cameras_gpu_tests;
#[cfg(test)]
mod glance_tests;
#[cfg(test)]
mod gpu_tests;
#[cfg(test)]
mod share_tests;
#[cfg(test)]
mod switch_gpu_tests;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod trial_gpu_tests;
