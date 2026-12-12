//! The panic hook: a panic's message, place and backtrace go through the one logger.
//! Nothing else is written at a crash: a backup of a scene mid-change could be broken.

use std::any::Any;
use std::backtrace::Backtrace;

use log::Level;

/// Under `rusty::`, so the console keeps it too.
pub const TARGET: &str = "rusty::panic";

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
        if log::log_enabled!(target: TARGET, Level::Error) {
            log::error!(target: TARGET, "{text}");
            log::logger().flush();
        } else {
            // No logger, or one filtered to silence (`RUST_LOG=off`): still said.
            eprintln!("{text}");
        }
    }));
}

pub fn report(thread: Option<&str>, place: &str, message: &str, trace: &Backtrace) -> String {
    let thread = thread.unwrap_or("<unnamed>");
    format!("[Panic] thread '{thread}' panicked at {place}: {message}\nbacktrace:\n{trace}")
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
