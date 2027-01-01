use super::{say, verdict, Verdict};

#[test]
fn a_test_up_to_its_budget_says_nothing() {
    assert_eq!(verdict("lab", 760.0, 1000.0), Verdict::Under);
    assert_eq!(verdict("lab", 1000.0, 1000.0), Verdict::Under);
}

#[test]
fn a_test_over_its_budget_passes_with_a_warning() {
    let Verdict::Over(line) = verdict("grove", 1011.0, 1000.0) else {
        panic!("1,011 of 1,000 is over, not a runaway");
    };
    assert!(
        line.starts_with("warning: grove used 1011 yardsticks, over its budget of 1000"),
        "{line}"
    );
    assert!(matches!(verdict("grove", 3000.0, 1000.0), Verdict::Over(_)));
}

#[test]
fn a_test_past_three_times_its_budget_is_a_runaway() {
    let Verdict::Runaway(line) = verdict("grove", 3001.0, 1000.0) else {
        panic!("3,001 of 1,000 is a runaway");
    };
    assert!(
        line.starts_with("grove: a runaway, 3001 yardsticks, over 3 times its budget of 1000"),
        "{line}"
    );
}

#[test]
fn the_job_summary_keeps_what_it_held_and_gains_a_line_for_each_warning() {
    let summary = crate::temp::dir().join("summary.md");
    std::fs::write(&summary, "# Tests\n").unwrap();
    say("warning: lab", Some(&summary)).unwrap();
    say("warning: city", Some(&summary)).unwrap();
    let text = std::fs::read_to_string(&summary).unwrap();
    assert_eq!(text, "# Tests\n- warning: lab\n- warning: city\n");
    say("outside CI", None).unwrap();
}
