use super::*;

const SPEC: Spec = Spec {
    prefix: "demo",
    files: 3,
    per_file: 100,
};

#[test]
fn rotation_keeps_the_newest_files_and_whole_lines() {
    let dir = rusty_test_support::temp::dir();
    for i in 0..40 {
        append(&dir, &SPEC, &format!(r#"{{"i":{i}}}"#)).unwrap();
    }
    let found = numbered_as(&dir, "demo");
    assert_eq!(found.len(), 3, "{found:?}");
    assert!(found[0].0 > 0, "the oldest were deleted: {found:?}");
    let mut seen = Vec::new();
    for (_, path) in &found {
        let text = std::fs::read_to_string(path).unwrap();
        assert!(text.len() as u64 <= SPEC.per_file);
        for line in text.lines() {
            let value: serde_json::Value = serde_json::from_str(line).unwrap();
            seen.push(value["i"].as_u64().unwrap());
        }
    }
    assert!(seen.windows(2).all(|w| w[0] + 1 == w[1]), "{seen:?}");
    assert_eq!(seen.last(), Some(&39));
}

#[test]
fn a_line_longer_than_a_file_still_lands_alone() {
    let dir = rusty_test_support::temp::dir();
    append(&dir, &SPEC, &"x".repeat(300)).unwrap();
    append(&dir, &SPEC, "next").unwrap();
    assert_eq!(numbered_as(&dir, "demo").len(), 2);
}

#[test]
fn threads_append_whole_lines() {
    let dir = rusty_test_support::temp::dir();
    let spec = Spec {
        files: 3,
        per_file: 1 << 20,
        ..SPEC
    };
    std::thread::scope(|scope| {
        for t in 0..4 {
            let (dir, spec) = (&dir, &spec);
            scope.spawn(move || {
                for i in 0..50 {
                    append(
                        dir,
                        spec,
                        &format!(r#"{{"t":{t},"pad":"{}"}}"#, "p".repeat(i)),
                    )
                    .unwrap();
                }
            });
        }
    });
    let text = std::fs::read_to_string(&numbered_as(&dir, "demo")[0].1).unwrap();
    assert_eq!(text.lines().count(), 200);
    assert!(text
        .lines()
        .all(|l| serde_json::from_str::<serde_json::Value>(l).is_ok()));
}
