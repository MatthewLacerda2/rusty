use std::sync::OnceLock;

/// The target of an error that ends the process: `Forward` hands its text to the crash sink.
pub const CRASH_TARGET: &str = "rusty_crash";

static CRASH_SINK: OnceLock<fn(&str)> = OnceLock::new();

/// Registers what keeps a crash's text (the frame log's file); the first one stays.
/// It runs on the crashing thread: it must not wait on anything the crash may hold.
pub fn on_crash(sink: fn(&str)) {
    let _ = CRASH_SINK.set(sink);
}

pub(crate) fn crashed(text: &str) {
    if let Some(sink) = CRASH_SINK.get() {
        sink(text);
    }
}
