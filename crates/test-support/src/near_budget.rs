//! A test's budget says so before it is spent: past nine tenths of it the test still passes, and
//! warns in its log and in CI's job summary, so whoever used up the room reads it, not the
//! author of the next change.

use std::io::Write;
use std::path::Path;

/// The share of a budget past which [`warning`] speaks.
const NEAR: f64 = 0.9;

/// The line for `name`, `used` of `budget` yardsticks, when it passes with under a tenth to spare.
pub fn warning(name: &str, used: f64, budget: f64) -> Option<String> {
    (used > NEAR * budget && used <= budget).then(|| {
        format!(
            "warning: {name} used {used:.0} yardsticks, {:.0}% of its budget of {budget:.0}: \
             make it cheaper now, or a slower machine fails an unrelated pull request",
            100.0 * used / budget
        )
    })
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
#[path = "near_budget_tests.rs"]
mod tests;
