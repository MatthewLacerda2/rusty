//! The longest of a walk's frames, and what it spent its time on.

use std::collections::BTreeMap;

use crate::bench::scenes::SceneReport;
use crate::bench::Samples;

/// A row under this is left out of a split.
const LEAST_MS: f64 = 0.1;

/// Beside the `cpu.`, `render.` and `gpu.` rows.
const OUTSIDE: [&str; 4] = [
    "tick_outside_ms",
    "draw_outside_ms",
    "gpu_raw_ms",
    "gpu_between_submits_ms",
];

pub(super) type Split = Vec<(String, f64)>;

#[derive(Default)]
pub(super) struct Longest {
    pub ms: Option<f64>,
    pub split: Split,
}

impl Longest {
    /// Whether this frame is the longest so far. A tie keeps the first.
    pub fn time(&mut self, wall: Option<f64>, split: &Split) -> bool {
        let longer = wall.filter(|&ms| self.ms.is_none_or(|most| ms > most));
        if longer.is_some() {
            self.ms = longer;
            self.split.clone_from(split);
        }
        longer.is_some()
    }

    pub fn push(&self, report: &mut SceneReport, total: &str, prefix: &str) {
        let Some(ms) = self.ms else {
            return;
        };
        report.push_value(total, ms);
        for (row, ms) in &self.split {
            report.push_value(&format!("{prefix}.{row}"), *ms);
        }
    }
}

/// Samples per row at the last frame: one that grew ran on this one.
#[derive(Default)]
pub(super) struct Held(BTreeMap<String, usize>);

impl Held {
    pub fn split_of(&mut self, samples: &Samples) -> Split {
        let timed = |row: &&String| {
            let stage = ["cpu.", "render.", "gpu."];
            stage.iter().any(|kind| row.starts_with(kind)) || OUTSIDE.contains(&row.as_str())
        };
        // A wall time is split, so the `cpu.` and `render.` rows go back to the time they
        // took on it, each by the clock it was scaled with.
        let clock = |row: &str| {
            let pct = samples.values(row).last();
            pct.map_or(1.0, |pct| pct / 100.0)
        };
        let (tick, draw) = (clock("cpu_clock_pct"), clock("renderer_clock_pct"));
        let measured = |row: &str, ms: f64| match row.split_once('.') {
            Some(("cpu", _)) => ms / tick,
            Some(("render", _)) => ms / draw,
            _ => ms,
        };
        let mut split = Vec::new();
        for row in samples.rows().filter(timed) {
            let values = samples.values(row);
            let before = self.0.insert(row.clone(), values.len());
            let ran = values.last().filter(|_| before != Some(values.len()));
            let ran = ran.map(|&ms| measured(row, ms));
            if let Some(ms) = ran.filter(|&ms| ms >= LEAST_MS) {
                split.push((row.clone(), ms));
            }
        }
        split
    }
}
