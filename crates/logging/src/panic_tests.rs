use std::backtrace::Backtrace;

use std::cell::RefCell;

use super::{emit, message, report};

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

// The sink runs on the crashing thread, the test's own.
thread_local! {
    static KEPT: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn keep(text: &str) {
    KEPT.with_borrow_mut(|kept| kept.push(text.to_string()));
}

#[test]
fn a_panic_reaches_stderr_and_the_crash_sink_whatever_the_loggers_filters_say() {
    // No logger is installed here, the strictest filter there is; `quietly` is the other one.
    crate::on_crash(keep);
    let mut stderr = Vec::new();
    rusty_core::quiet::quietly(|| emit("boom", &mut stderr));
    assert_eq!(String::from_utf8(stderr).unwrap(), "[Panic] boom\n");
    assert_eq!(KEPT.take(), ["[Panic] boom"]);
}

#[test]
fn a_crash_record_reaches_the_sink_even_inside_quietly() {
    crate::on_crash(keep);
    crate::init();
    // lint: allow(log-tag) a test record, not an engine warning
    rusty_core::quiet::quietly(|| log::error!(target: crate::CRASH_TARGET, "[Asset] lost"));
    assert_eq!(KEPT.take(), ["[Asset] lost"]);
}
