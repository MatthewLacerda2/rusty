//! A test's CPU budget is a signal: over it the test passes and warns, in its log and in CI's job
//! summary. Only a runaway, [`RUNAWAY`] times the budget, fails.

use std::io::Write;
use std::path::Path;

/// The multiple of a budget past which a test fails: runners differ by about twice, so this far
/// over is a loop that does not end well.
pub const RUNAWAY: f64 = 3.0;

/// What `used` of a budget means, with the line that says it.
#[derive(Debug, PartialEq)]
pub enum Verdict {
    Under,
    /// Passes, and warns.
    Over(String),
    /// Fails.
    Runaway(String),
}

/// The verdict on `name`, `used` of `budget` yardsticks.
pub fn verdict(name: &str, used: f64, budget: f64) -> Verdict {
    if used > RUNAWAY * budget {
        Verdict::Runaway(format!(
            "{name}: a runaway, {used:.0} yardsticks, over {RUNAWAY} times its budget of \
             {budget:.0}: no slow runner reads this, so find the loop that does not end well"
        ))
    } else if used > budget {
        Verdict::Over(format!(
            "warning: {name} used {used:.0} yardsticks, over its budget of {budget:.0}: it \
             passes, as a slow runner reads this too; if its work grew, make it cheaper"
        ))
    } else {
        Verdict::Under
    }
}

/// Prints `line`, and appends it to the job summary at `summary`.
pub fn say(line: &str, summary: Option<&Path>) -> std::io::Result<()> {
    println!("{line}");
    let Some(summary) = summary else {
        return Ok(());
    };
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(summary)?;
    // One write: tests in other processes append too.
    file.write_all(format!("- {line}\n").as_bytes())
}

#[cfg(test)]
#[path = "over_budget_tests.rs"]
mod tests;
