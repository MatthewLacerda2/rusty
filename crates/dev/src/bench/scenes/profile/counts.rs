//! Counts beside the profile's samples, each the sum of its samples' periods.

use std::collections::BTreeMap;
use std::fmt::Write;

use super::folded::Folded;

pub const TOP_MISSES: usize = 20;
pub const INSTRUCTIONS: &str = "instructions:u";
pub const MISSES: &str = "cache-misses:u";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Counts {
    /// Zero where a timer samples.
    pub cycles: u64,
    pub instructions: u64,
    pub misses: u64,
    pub missed_by: BTreeMap<String, u64>,
    /// Why not counted, so the count is no zero.
    pub no_instructions: Option<String>,
    pub no_misses: Option<String>,
}

impl Counts {
    /// False for a clock or cycles sample: the profile's own tables count those.
    pub fn count(&mut self, event: &str, period: u64, leaf: Option<&str>) -> bool {
        if event.starts_with("instructions") {
            self.instructions += period;
        } else if event.starts_with("cache-misses") {
            self.misses += period;
            if let Some(leaf) = leaf {
                *self.missed_by.entry(leaf.to_string()).or_default() += period;
            }
        } else {
            if event.starts_with("cycles") {
                self.cycles += period;
            }
            return false;
        }
        true
    }

    pub fn summary(&self, frames: u32) -> String {
        let mut out = String::new();
        match &self.no_instructions {
            None => {
                let _ = writeln!(out, "instructions: {}", self.instructions);
                if self.cycles > 0 {
                    let ipc = self.instructions as f64 / self.cycles as f64;
                    let _ = writeln!(out, "instructions per cycle: {ipc:.2}");
                }
            }
            // With neither counted, the misses' line says it all.
            Some(why) if self.no_misses.is_none() => {
                let _ = writeln!(out, "instructions: not counted here ({why})");
            }
            Some(_) => {}
        }
        if let Some(why) = &self.no_misses {
            let _ = writeln!(out, "cache misses: not counted here ({why})");
            return out;
        }
        let _ = writeln!(out, "cache misses: {}", self.misses);
        if self.instructions > 0 {
            let per = self.misses as f64 * 1000.0 / self.instructions as f64;
            let _ = writeln!(out, "cache misses per 1,000 instructions: {per:.2}");
        }
        if frames > 0 {
            let per = self.misses as f64 / f64::from(frames);
            let _ = writeln!(out, "cache misses per frame: {per:.0}");
        }
        out
    }

    /// Empty when no miss was counted.
    pub fn table(&self, samples: &Folded) -> String {
        if self.misses == 0 {
            return String::new();
        }
        let own = samples.own();
        let all = samples.samples().max(1) as f64;
        let mut rows: Vec<(&String, &u64)> = self.missed_by.iter().collect();
        rows.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
        let mut out = format!(
            "\nby cache misses, self (top {TOP_MISSES}):\n{:>8} {:>8} {:>12}  function\n",
            "% misses", "% cycles", "misses"
        );
        for (name, &n) in rows.into_iter().take(TOP_MISSES) {
            let missed = n as f64 / self.misses as f64 * 100.0;
            let ran = own.get(name.as_str()).copied().unwrap_or(0) as f64 / all * 100.0;
            let _ = writeln!(out, "{missed:>7.2}% {ran:>7.2}% {n:>12}  {name}");
        }
        out
    }
}

#[cfg(test)]
#[path = "counts_tests.rs"]
mod tests;
