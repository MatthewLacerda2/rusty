use std::cell::{Cell, RefCell};
use std::time::Instant;

use super::GpuTimer;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FrameCost {
    /// CPU ms from the frame's start to its end: recording it, not the GPU's work.
    pub cpu_ms: f64,
    pub frames: u64,
    /// The frame first drew a scene loaded over another during Play: its stages are timed
    /// whether `Renderer::time_stages` is on or not.
    pub level_change: bool,
}

impl GpuTimer {
    /// `Renderer::lap` for a pass that holds the timer, not the renderer (the
    /// shadow sweeps' caster gather).
    pub fn lap(&self, stage: &'static str) {
        self.cpu.lap(stage);
    }
}

#[derive(Default)]
pub(super) struct CpuFrame {
    started: Cell<Option<Instant>>,
    lapped: Cell<Option<Instant>>,
    /// This frame's laps so far, ms by stage, in the order first lapped.
    laps: RefCell<Vec<(&'static str, f64)>>,
    cost: FrameCost,
    stages: Vec<(&'static str, f64)>,
    pub(super) aside: bool,
    staged: bool,
    level_change: Cell<bool>,
}

impl CpuFrame {
    pub(super) fn begin(&self, level_change: bool) -> bool {
        if !self.aside {
            let now = Instant::now();
            self.started.set(Some(now));
            self.level_change.set(level_change);
            self.lapped
                .set((self.staged || level_change).then_some(now));
            self.laps.borrow_mut().clear();
        }
        !self.aside
    }

    pub(super) fn lap(&self, stage: &'static str) {
        let Some(since) = self.lapped.get().filter(|_| !self.aside) else {
            return;
        };
        let now = Instant::now();
        let ms = (now - since).as_secs_f64() * 1000.0;
        self.lapped.set(Some(now));
        let mut laps = self.laps.borrow_mut();
        match laps.iter_mut().find(|(s, _)| *s == stage) {
            Some((_, sum)) => *sum += ms,
            None => laps.push((stage, ms)),
        }
    }

    pub(super) fn end(&mut self) {
        self.lap("finish");
        self.lapped.set(None);
        if let Some(start) = self.started.take() {
            self.cost.cpu_ms = start.elapsed().as_secs_f64() * 1000.0;
            self.cost.frames = self.cost.frames.wrapping_add(1);
            self.cost.level_change = self.level_change.get();
            self.stages = std::mem::take(&mut *self.laps.borrow_mut());
        }
    }
}

impl GpuTimer {
    pub fn cost(&self) -> FrameCost {
        self.cpu.cost
    }

    /// Whether the device takes timestamps at all.
    pub fn times_gpu(&self) -> bool {
        self.queries.is_some()
    }

    /// The last frame's laps, ms by stage.
    pub fn stages(&self) -> &[(&'static str, f64)] {
        &self.cpu.stages
    }

    pub fn time_stages(&mut self, on: bool) {
        self.cpu.staged = on;
    }

    pub fn is_aside(&self) -> bool {
        self.cpu.aside
    }

    /// Aside, a render opens and ends no frame. Returns what it was.
    pub fn set_aside(&mut self, aside: bool) -> bool {
        std::mem::replace(&mut self.cpu.aside, aside)
    }
}
