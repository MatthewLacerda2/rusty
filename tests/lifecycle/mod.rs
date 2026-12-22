//! An invariant checked after a setup, each lifecycle event and each ordered pair of
//! them, every pair in a fresh headless session (`docs/testing.md`, *Lifecycle matrix*).

mod catches;
mod cell;
mod events;

pub use cell::Cell;

type Check = (&'static str, Box<dyn Fn(&Cell) -> Result<(), String>>);

pub struct Matrix {
    setup: Box<dyn Fn(&mut Cell)>,
    checks: Vec<Check>,
    during_play: Option<cell::DuringPlay>,
}

impl Matrix {
    /// The matrix saves the scene `setup` builds: the file is the setup's.
    pub fn new(setup: impl Fn(&mut Cell) + 'static) -> Self {
        Self {
            setup: Box::new(setup),
            checks: Vec::new(),
            during_play: None,
        }
    }

    /// Run inside every Play the events enter, for state that only exists in Play.
    pub fn during_play(mut self, run: impl Fn(&mut Cell) -> Result<(), String> + 'static) -> Self {
        self.during_play = Some(std::rc::Rc::new(run));
        self
    }

    pub fn check(
        mut self,
        name: &'static str,
        check: impl Fn(&Cell) -> Result<(), String> + 'static,
    ) -> Self {
        self.checks.push((name, Box::new(check)));
        self
    }

    pub fn holds(&self) {
        let failures = self.failures();
        assert!(
            failures.is_empty(),
            "the lifecycle matrix found {} failed cell(s):\n{}",
            failures.len(),
            failures.join("\n")
        );
    }

    /// `after <events>: <check>: <why>`, once per cell and check.
    pub fn failures(&self) -> Vec<String> {
        let mut failures = Vec::new();
        let n = events::EVENTS.len();
        for (index, (a, b)) in (0..n).flat_map(|a| (0..n).map(move |b| (a, b))).enumerate() {
            let mut cell = Cell::new(index);
            cell.during_play = self.during_play.clone();
            (self.setup)(&mut cell);
            if let Err(why) = cell.save() {
                return vec![format!("the setup's scene did not save: {why}")];
            }
            let mut ran: Vec<&str> = Vec::new();
            if index == 0 {
                self.check_cell(&cell, &ran, &mut failures);
            }
            for event in [&events::EVENTS[a], &events::EVENTS[b]] {
                ran.push(event.name);
                if let Err(why) = (event.run)(&mut cell) {
                    note(
                        &mut failures,
                        format!("{}: the event failed: {why}", label(&ran)),
                    );
                    break;
                }
                // A pair whose first event already broke a check says nothing new.
                if !self.check_cell(&cell, &ran, &mut failures) {
                    break;
                }
            }
        }
        failures
    }

    fn check_cell(&self, cell: &Cell, ran: &[&str], failures: &mut Vec<String>) -> bool {
        let mut held = true;
        for (name, check) in &self.checks {
            if let Err(why) = check(cell) {
                note(failures, format!("{}: {name}: {why}", label(ran)));
                held = false;
            }
        }
        held
    }
}

fn note(failures: &mut Vec<String>, line: String) {
    if !failures.contains(&line) {
        failures.push(line);
    }
}

fn label(ran: &[&str]) -> String {
    match ran {
        [] => "after the setup".to_string(),
        _ => format!("after {}", ran.join(" → ")),
    }
}
