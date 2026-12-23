//! Each costly engine step has a budget of CPU time, in yardsticks (`crate::yardstick`), so a
//! change that makes one several times slower fails here (`docs/testing.md`, *A costly step's
//! budget*). A step is one row of `steps!`.

mod navmesh;
mod streaming;

use std::time::Duration;

use crate::yardstick;

/// Repeats of the step, each beside a slice of the yardstick; the medians are compared.
const REPEATS: usize = 7;

struct Row {
    name: &'static str,
    /// Sets the step up; each call then runs it once and returns its CPU time.
    start: fn() -> Box<dyn FnMut() -> Duration>,
    /// Yardsticks, about 3× the cost measured.
    budget: f64,
}

macro_rules! steps {
    ($($name:ident: $start:path, $budget:literal;)*) => {
        $(
            #[test]
            fn $name() {
                within_budget(&Row { name: stringify!($name), start: $start, budget: $budget });
            }
        )*
    };
}

steps! {
    // named as its `make bench-scenes` row, without the unit
    nav_first_path: navmesh::first_path, 0.045;
    nav_tile_rebuild: navmesh::tile_rebuild, 2.3;
    stream_change_max: streaming::change, 0.25;
}

fn within_budget(row: &Row) {
    let mut step = (row.start)();
    let mut costs = Vec::new();
    let mut units = Vec::new();
    for _ in 0..REPEATS {
        units.extend(yardstick::samples(1));
        costs.push(step());
    }
    let (cost, unit) = (yardstick::median(&costs), yardstick::median(&units));
    match verdict(row, cost, unit) {
        Ok(line) => println!("{line}"),
        Err(line) => panic!("{line}"),
    }
}

fn verdict(row: &Row, cost: Duration, unit: Duration) -> Result<String, String> {
    let used = cost.as_secs_f64() / unit.as_secs_f64();
    let (name, budget) = (row.name, row.budget);
    let line = format!(
        "{name}: {:.1} ms of CPU, {used:.3} yardsticks of {:.1} ms, budget {budget}",
        cost.as_secs_f64() * 1e3,
        unit.as_secs_f64() * 1e3
    );
    if used <= budget {
        return Ok(line);
    }
    Err(format!(
        "{line}: over it. A change made this step slower: measure it before and after with \
         `make bench-scenes` (its row {name}_ms), then make it cheaper, or raise its budget in \
         tests/step_budget/mod.rs and say why"
    ))
}

#[test]
fn a_step_over_its_budget_fails_naming_its_row_cost_and_budget() {
    let row = Row {
        name: "swap",
        start: || Box::new(|| Duration::ZERO),
        budget: 0.5,
    };
    let unit = Duration::from_millis(200);
    assert!(verdict(&row, unit / 2, unit).is_ok(), "at its budget");
    let message = verdict(&row, unit, unit).unwrap_err();
    for part in [
        "swap: 200.0 ms",
        "1.000 yardsticks",
        "budget 0.5",
        "make bench-scenes",
        "swap_ms",
    ] {
        assert!(message.contains(part), "{part}: {message}");
    }
}
