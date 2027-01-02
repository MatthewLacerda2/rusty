use super::RULE;
use crate::rules::{allowed, test_code::test_lines, Finding};

fn check(path: &str, src: &str) -> Vec<Finding> {
    super::check(path, src, &test_lines(path, src, false))
}

const PASS: &str = "crates/render/src/passes/a.rs";
const SPAWNS: &str = "fn f() {\n    let a = std::thread::Builder::new();\n    std::thread::spawn(|| ());\n    thread::spawn(g);\n}\n";

#[test]
fn a_thread_started_by_hand_in_the_renderer_is_flagged() {
    let found = check(PASS, SPAWNS);
    let lines: Vec<usize> = found.iter().map(|f| f.line).collect();
    assert_eq!(lines, [2, 3, 4], "{found:?}");
    assert!(found.iter().all(|f| f.rule == RULE));
    assert!(found[0].message.contains("DeviceThread"));
    assert_eq!(check("crates/gpu/src/a.rs", SPAWNS).len(), 3);
    for crate_ in ["ibl", "postfx", "rays", "uidraw"] {
        assert_eq!(check(&format!("crates/{crate_}/src/a.rs"), SPAWNS).len(), 3);
    }
}

#[test]
fn the_owner_other_crates_tests_scopes_and_comments_pass() {
    for path in [
        "crates/gpu/src/device_thread.rs",
        "crates/render/src/passes/a_tests.rs",
        "crates/asset/src/a.rs",
    ] {
        assert!(check(path, SPAWNS).is_empty(), "{path}");
    }
    let joined = "std::thread::scope(|s| s.spawn(f));\n// thread::spawn(f)\nlet t = DeviceThread::start(n, w);\n";
    assert!(check(PASS, joined).is_empty());
    let gated = format!("#[cfg(test)]\nmod tests {{\n{SPAWNS}}}\n");
    assert!(check(PASS, &gated).is_empty());
}

#[test]
fn a_reasoned_allow_excuses_a_thread_that_never_calls_the_device() {
    let src = "// lint: allow(device-thread) reads files\nlet t = std::thread::Builder::new();\n";
    assert!(allowed(src, check(PASS, src)[0].line, RULE));
}
