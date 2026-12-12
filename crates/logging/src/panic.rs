//! The panic hook: a panic's message, place and backtrace go through the one logger.
//! Nothing else is written at a crash: a backup of a scene mid-change could be broken.

use std::any::Any;
use std::backtrace::Backtrace;

use log::{Level, Log};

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
        // The console's copy dies with the process: stderr must hold it.
        if !reaches_stderr(crate::installed_stderr()) {
            eprintln!("[Panic] {text}");
        }
    }));
}

/// Whether the hook's own record prints on `stderr` (`rusty_logging::init`'s, `None`
/// when another logger or none holds the process), not whether any logger takes it.
pub fn reaches_stderr(stderr: Option<&env_logger::Logger>) -> bool {
    let metadata = log::Metadata::builder()
        .level(Level::Error)
        .target(module_path!())
        .build();
    stderr.is_some_and(|stderr| stderr.enabled(&metadata))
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
