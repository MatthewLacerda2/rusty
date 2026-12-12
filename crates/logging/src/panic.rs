//! The panic hook: the message, place and backtrace go through the one logger, then
//! to `stderr` and the crash sink (the frame log's file), which no filter reaches.
//! Nothing else is written at a crash: a scene backup mid-change could be broken.

use std::any::Any;
use std::backtrace::Backtrace;

/// Every binary's (`rusty::init`). A test binary keeps std's hook: its panics are its
/// failures, reported by the test runner.
pub fn install() {
    std::panic::set_hook(Box::new(|info| {
        let message = message(info.payload());
        let place = info.location().map_or_else(
            || "an unknown place".to_string(),
            |at| format!("{}:{}:{}", at.file(), at.line(), at.column()),
        );
        let thread = std::thread::current();
        let text = report(thread.name(), &place, &message, &Backtrace::force_capture());
        log::error!("[Panic] {text}");
        log::logger().flush();
        // A filter (`RUST_LOG`, `quietly`) may have dropped the record: twice beats lost.
        emit(&text, &mut std::io::stderr());
    }));
}

/// What no filter reaches: the panic's line on `stderr` and the crash sink's copy.
pub fn emit(text: &str, stderr: &mut dyn std::io::Write) {
    let line = format!("[Panic] {text}");
    let _ = writeln!(stderr, "{line}");
    crate::crashed(&line);
}

pub fn report(thread: Option<&str>, place: &str, message: &str, trace: &Backtrace) -> String {
    let thread = thread.unwrap_or("<unnamed>");
    format!("thread '{thread}' panicked at {place}: {message}\nbacktrace:\n{trace}")
}

/// `panic!`'s payload is a `&str` or a `String`; anything else (`panic_any`) is unnamed.
pub fn message(payload: &(dyn Any + Send)) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        return (*text).to_string();
    }
    match payload.downcast_ref::<String>() {
        Some(text) => text.clone(),
        None => "a panic with no message".to_string(),
    }
}

#[cfg(test)]
#[path = "panic_tests.rs"]
mod tests;
