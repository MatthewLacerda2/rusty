use super::{say, warning};

#[test]
fn a_test_near_its_budget_warns_and_one_with_room_does_not() {
    let line = warning("lab", 910.0, 1000.0).expect("91% warns");
    assert!(
        line.starts_with("warning: lab used 910 yardsticks, 91% of its budget of 1000"),
        "{line}"
    );
    assert_eq!(warning("lab", 890.0, 1000.0), None, "89% has room");
    assert_eq!(
        warning("lab", 1010.0, 1000.0),
        None,
        "over it, the budget's own failure speaks"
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
