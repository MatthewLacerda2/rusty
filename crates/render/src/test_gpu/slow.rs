//! A test of a shader some software drivers take minutes to compile.

use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::Duration;

/// None in CI: a skip there would lose the only cover the shader has.
pub(crate) fn limit_unless_required(limit: Duration) -> Option<Duration> {
    (!crate::gpu_required()).then_some(limit)
}

/// Runs `test`, which calls its argument once the shader has run. Past `limit` it is left
/// running and the skip is printed (`success-output` in `.config/nextest.toml` shows it).
/// `None` waits.
pub(crate) fn skip_past(
    (what, limit): (&str, Option<Duration>),
    test: impl FnOnce(&dyn Fn()) + Send + 'static,
) -> bool {
    let (tell, ran) = channel();
    let run = std::thread::spawn(move || {
        test(&|| {
            let _ = tell.send(());
        })
    });
    let waited = limit.map(|limit| ran.recv_timeout(limit));
    if let (Some(limit), Some(Err(RecvTimeoutError::Timeout))) = (limit, waited) {
        eprintln!(
            "[gpu] SKIPPED: {what} is not tested here, this driver did not compile its \
             shader in {limit:?}; {}=1 waits for it, as CI does",
            crate::REQUIRE_GPU_ENV
        );
        return false;
    }
    if let Err(panic) = run.join() {
        std::panic::resume_unwind(panic);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_shader_past_its_limit_is_skipped() {
        let slow = |ran: &dyn Fn()| {
            std::thread::sleep(Duration::from_millis(300));
            ran();
        };
        let limit = Some(Duration::from_millis(20));
        assert!(!skip_past(("it", limit), slow), "past the limit");
        assert!(
            skip_past(("it", None), slow),
            "waited for where a GPU is required"
        );
        let fails = |ran: &dyn Fn()| {
            ran();
            panic!("a capture off the bake");
        };
        let long = Some(Duration::from_secs(60));
        let failed = std::panic::catch_unwind(|| skip_past(("it", long), fails));
        assert!(failed.is_err(), "a failure is no skip");
    }
}
