//! The rows of a scene's level change: what each load's worst frames cost.

use super::fold::over_runs;
use super::report::Row;
use crate::capture::RenderedFrame;
use crate::stats::MADE;
use rusty_core::frame_stats::FrameStats;

/// Loads a scene's round makes: a hitch shows on some loads and not on others.
pub const LEVEL_CHANGES: u32 = 9;

/// One load of a scene over itself, its frames in ms.
#[derive(Clone, Debug, Default)]
pub struct Change {
    warm_ms: f64,
    swap_ms: f64,
    after_ms: f64,
    split: Vec<Row>,
}

impl Change {
    /// A frame the old scene drew while the load went on.
    pub fn before(&mut self, ms: f64) {
        self.warm_ms = self.warm_ms.max(ms);
    }

    /// The frame that swapped the new scene in and drew it, `draw` the CPU's speed across
    /// its draw.
    pub fn swap(&mut self, ms: f64, drawn: &RenderedFrame, draw: Option<f64>, stats: &FrameStats) {
        self.swap_ms = ms;
        // The load probe's steps, `load_ms` their sum.
        for (key, s) in stats.metrics.iter().filter(|(k, _)| k.starts_with("load_")) {
            self.split
                .push(Row::value(format!("level_change.{key}"), s.last));
        }
        let row = |name: &str, value| Row::value(format!("level_change.{name}"), value);
        // The frame's last tick is the new scene's first.
        let tick = stats.get("frame_ms").map_or(0.0, |s| s.last);
        self.split.push(row("tick_ms", tick));
        let systems = stats.tick_systems.iter();
        self.split
            .extend(systems.map(|(name, ms)| row(&format!("cpu.{name}"), *ms)));
        if let Some(draw) = draw {
            self.split.push(row("renderer_ms", drawn.cpu_ms * draw));
            self.split.push(row("renderer_raw_ms", drawn.cpu_ms));
            self.split.push(row("renderer_clock_pct", draw * 100.0));
            let stages = drawn.stages.iter();
            self.split
                .extend(stages.map(|(stage, ms)| row(&format!("render.{stage}"), ms * draw)));
        }
        let counters = drawn.counters.pairs().into_iter();
        let made = counters.filter(|(name, _)| MADE.contains(name));
        self.split
            .extend(made.map(|(name, n)| row(&format!("count.{name}"), n as f64)));
    }

    pub fn after(&mut self, ms: f64) {
        self.after_ms = self.after_ms.max(ms);
    }

    fn rows(&self) -> Vec<Row> {
        let worst = self.warm_ms.max(self.swap_ms).max(self.after_ms);
        let mut rows = vec![
            Row::value("level_change_ms".into(), worst),
            Row::value("level_change.warm_ms".into(), self.warm_ms),
            Row::value("level_change.swap_ms".into(), self.swap_ms),
            Row::value("level_change.after_ms".into(), self.after_ms),
        ];
        rows.extend(self.split.iter().cloned());
        rows
    }
}

pub fn rows(changes: &[Change]) -> Vec<Row> {
    over_runs(&changes.iter().map(Change::rows).collect::<Vec<_>>())
}

#[cfg(test)]
#[path = "level_tests.rs"]
mod tests;
