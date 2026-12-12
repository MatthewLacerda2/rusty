use std::backtrace::Backtrace;

use super::{message, reaches_stderr, report};

#[test]
fn a_report_names_the_thread_the_place_and_the_message() {
    let text = report(Some("main"), "src/a.rs:3:9", "boom", &Backtrace::disabled());
    assert!(text.starts_with("thread 'main' panicked at src/a.rs:3:9: boom"));
    assert!(text.contains("backtrace:"), "{text}");
    let unnamed = report(None, "x", "y", &Backtrace::disabled());
    assert!(unnamed.contains("thread '<unnamed>'"), "{unnamed}");
}

#[test]
fn a_payload_reads_as_its_text_or_says_it_has_none() {
    let caught = std::panic::catch_unwind(|| panic!("formatted {}", 7)).unwrap_err();
    assert_eq!(message(caught.as_ref()), "formatted 7");
    let literal: Box<dyn std::any::Any + Send> = Box::new("plain");
    assert_eq!(message(literal.as_ref()), "plain");
    let other: Box<dyn std::any::Any + Send> = Box::new(3_u8);
    assert_eq!(message(other.as_ref()), "a panic with no message");
}

#[test]
fn a_panic_goes_to_stderr_itself_unless_the_filter_prints_the_hooks_record() {
    let filtered = |spec: &str| env_logger::Builder::new().parse_filters(spec).build();
    assert!(
        !reaches_stderr(Some(&filtered("wgpu_core=warn"))),
        "a module-only filter"
    );
    assert!(!reaches_stderr(Some(&filtered("off"))));
    assert!(!reaches_stderr(None), "another logger, or none");
    assert!(reaches_stderr(Some(&filtered("warn"))));
    assert!(reaches_stderr(Some(&filtered("rusty_logging=error"))));
}
