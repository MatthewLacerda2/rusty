use super::super::perf::parse;
use super::super::window::Window;
use super::*;

const OWN: &str = "bench-scenes";
const WINDOW: [Window; 1] = [Window {
    start: 1_000_000_000,
    end: 2_000_000_000,
}];

/// A sample as `perf script -F time,event,period,ip,sym,dso` prints it.
fn sample(secs: &str, period: u64, event: &str, leaf: &str) -> String {
    let frame = |sym: &str| format!("\t    55d0c0ffee10 {sym} (/x/bench-scenes)\n");
    let stack = frame(leaf) + &frame("main");
    format!("  {secs}: {period:>10} {event:>14}: \n{stack}\n")
}

fn read(samples: &[String]) -> (Folded, Counts) {
    let (folded, tally, counts) = parse(&samples.concat(), &WINDOW, OWN);
    assert_eq!(tally.samples, folded.samples());
    (folded, counts)
}

#[test]
fn each_event_sums_its_periods_and_only_cycles_fill_the_tables() {
    let cycles = [
        sample("1.1", 4000, "cycles:u", "work"),
        sample("1.4", 6000, "cycles:u", "work"),
    ];
    let others = [
        sample("1.2", 700, "instructions:u", "work"),
        sample("1.3", 30, "cache-misses:u", "fetch"),
        sample("1.5", 20_000, "instructions:u", "fetch"),
        sample("1.6", 12, "cache-misses:u", "fetch"),
        // Outside the window: left out of every count.
        sample("0.5", 9, "cache-misses:u", "fetch"),
        sample("2.5", 9, "instructions:u", "fetch"),
        sample("2.5", 9, "cycles:u", "work"),
    ];
    let (alone, _) = read(&cycles);
    let (mixed, counts) = read(&[&cycles[..], &others[..]].concat());
    assert_eq!(mixed, alone);
    assert_eq!(mixed.samples(), 2);
    assert_eq!(
        (counts.cycles, counts.instructions, counts.misses),
        (10_000, 20_700, 42)
    );
    assert_eq!(counts.missed_by.get("fetch"), Some(&42));
    let said = counts.summary(3);
    assert!(said.contains("instructions per cycle: 2.07\n"), "{said}");
    assert!(
        said.contains("cache misses per 1,000 instructions: 2.03\n"),
        "{said}"
    );
    assert!(said.contains("cache misses per frame: 14\n"), "{said}");
}

#[test]
fn a_refused_event_reads_not_counted_and_one_that_saw_none_reads_zero() {
    let (_, mut counts) = read(&[sample("1.1", 4000, "cycles:u", "work")]);
    let ran = counts.summary(1);
    assert!(ran.contains("cache misses: 0\n"), "{ran}");
    counts.no_misses = Some("The cache-misses:u event is not supported.".into());
    let refused = counts.summary(1);
    assert!(
        refused.contains(
            "cache misses: not counted here (The cache-misses:u event is not supported.)\n"
        ),
        "{refused}"
    );
    assert!(!refused.contains("per frame"), "{refused}");
    // Instructions still counted: they stay.
    assert!(refused.contains("instructions: 0\n"), "{refused}");
    counts.no_instructions = Some("no".into());
    assert_eq!(
        counts.summary(1),
        "cache misses: not counted here (The cache-misses:u event is not supported.)\n"
    );
}

#[test]
fn a_timers_samples_make_the_profile_and_no_cycle_count() {
    let (folded, counts) = read(&[sample("1.1", 2_000_000, "task-clock:uH", "work")]);
    assert_eq!((folded.samples(), counts.cycles), (1, 0));
}

#[test]
fn a_function_that_misses_much_and_runs_little_tops_the_misses_only() {
    let mut samples: Vec<String> = (0..9)
        .map(|_| sample("1.1", 1000, "cycles:u", "compute"))
        .collect();
    samples.push(sample("1.2", 1000, "cycles:u", "chase"));
    samples.push(sample("1.3", 90, "cache-misses:u", "chase"));
    samples.push(sample("1.4", 10, "cache-misses:u", "compute"));
    let (folded, counts) = read(&samples);
    let table = counts.table(&folded);
    assert!(
        table.contains(" 90.00%   10.00%           90  chase"),
        "{table}"
    );
    assert!(
        table.contains(" 10.00%   90.00%           10  compute"),
        "{table}"
    );
    assert!(table.find("chase") < table.find("compute"), "{table}");
    assert_eq!(folded.tops().0[0].0, "compute");
}
