//! The budget reads CPU time in yardsticks (`crate::yardstick`): a child that sleeps past it
//! passes, one that spins far past it fails as a runaway, one that hangs is killed.

use std::process::Command;
use std::time::Duration;

use rusty_test_support::over_budget;

use super::measure;
use super::measure::Measured;
use crate::yardstick;

pub(super) struct Budget {
    pub units: f64,
    pub unit: Duration,
}

impl Budget {
    pub fn of(&self, cpu: Duration) -> f64 {
        cpu.as_secs_f64() / self.unit.as_secs_f64()
    }
}

/// Fails a runaway or a hung run; else gives the warning of one over `budget`.
pub(super) fn verdict(
    name: &str,
    run: &Measured,
    budget: &Budget,
) -> Result<Option<String>, String> {
    let cpu = run.cpu.as_secs_f64();
    let warning = match over_budget::verdict(name, budget.of(run.cpu), budget.units) {
        over_budget::Verdict::Runaway(message) => {
            return Err(format!(
                "{message} (`game --test` used {cpu:.1} s of CPU; one yardstick is {:.2} s)",
                budget.unit.as_secs_f64()
            ));
        }
        over_budget::Verdict::Over(warning) => Some(warning),
        over_budget::Verdict::Under => None,
    };
    if run.killed {
        return Err(format!(
            "{name}: `game --test` hung: killed after {:.1} s of wall time (the HANG \
             ceiling) having used only {cpu:.1} s of CPU; it waits on something",
            run.wall.as_secs_f64()
        ));
    }
    Ok(warning)
}

// The proofs run `sh` and read `wait4`'s CPU time, which a sleeping child does
// not spend.
fn sh(script: &str, ceiling: Duration) -> Measured {
    measure::run(Command::new("sh").arg("-c").arg(script), ceiling)
}

fn tenths() -> Budget {
    Budget {
        units: 2.0,
        unit: Duration::from_millis(100),
    }
}

#[test]
fn a_child_that_sleeps_past_its_budget_passes() {
    let budget = tenths();
    let run = sh("sleep 1.5; echo slept", Duration::from_secs(10));
    assert!(
        run.wall > Duration::from_millis(200),
        "it slept {:?}",
        run.wall
    );
    assert!(
        budget.of(run.cpu) < 2.0,
        "sleeping costs no CPU: {:?}",
        run.cpu
    );
    assert_eq!(String::from_utf8_lossy(&run.output.stdout), "slept\n");
    assert!(run.output.status.success());
    assert_eq!(verdict("sleeper", &run, &budget), Ok(None));
}

#[test]
fn a_child_that_spins_past_its_budget_fails_naming_it() {
    // 3 s: the spinner gets a runaway's 0.6 s of CPU on a fifth of a core.
    let run = sh("while :; do :; done", Duration::from_secs(3));
    assert!(
        run.cpu > Duration::from_millis(600),
        "it spun only {:?}",
        run.cpu
    );
    let message = verdict("spinner", &run, &tenths()).unwrap_err();
    assert!(
        message.starts_with("spinner: a runaway, ") && message.contains("times its budget of 2"),
        "{message}"
    );
}

#[test]
fn a_child_that_hangs_is_killed_at_the_ceiling() {
    let run = sh("exec sleep 30", Duration::from_secs(1));
    assert!(
        run.killed && run.wall < Duration::from_secs(10),
        "{:?}",
        run.wall
    );
    assert!(!run.output.status.success());
    let message = verdict("sleepy", &run, &tenths()).unwrap_err();
    assert!(
        message.starts_with("sleepy: ") && message.contains("hung"),
        "{message}"
    );
}

#[test]
fn the_sampler_takes_slices_through_its_window() {
    let sampler = yardstick::Sampler::start();
    std::thread::sleep(yardstick::IDLE * 2);
    let slices = sampler.finish();
    assert!(slices.len() >= 3, "{} slices", slices.len());
    assert!(slices.iter().all(|s| *s > Duration::ZERO), "{slices:?}");
}

#[test]
fn the_yardstick_spends_cpu_on_this_thread() {
    let samples = yardstick::samples(5);
    assert_eq!(samples.len(), 5);
    let unit = yardstick::median(&samples);
    assert!(unit > Duration::from_millis(10), "{unit:?}");
}
