//! A test of a shader some software drivers take minutes to compile.

use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::Duration;

/// None in CI: a skip there would lose the only cover the shader has.
pub(crate) fn limit_unless_required(limit: Duration) -> Option<Duration> {
    (!crate::gpu_required()).then_some(limit)
}

/// Tells `skip_past` that the shader has run.
pub(crate) struct Ran(Sender<()>);

impl Ran {
    /// Waits for the submitted work first: lavapipe compiles a shader at its first dispatch, on
    /// its queue's thread, long after the submit returned.
    pub(crate) fn once_idle(&self, device: &wgpu::Device) {
        (device.poll(wgpu::PollType::wait_indefinitely())).expect("the GPU finishes its work");
        self.tell();
    }

    fn tell(&self) {
        let _ = self.0.send(());
    }
}

/// Runs `test`, which tells its argument once the shader has run. Past `limit` it is left
/// running and the skip is printed (`success-output` in `.config/nextest.toml` shows it).
/// `None` waits.
pub(crate) fn skip_past(
    (what, limit): (&str, Option<Duration>),
    test: impl FnOnce(&Ran) + Send + 'static,
) -> bool {
    let (tell, ran) = channel();
    let run = std::thread::spawn(move || test(&Ran(tell)));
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
        let slow = |ran: &Ran| {
            std::thread::sleep(Duration::from_millis(300));
            ran.tell();
        };
        let limit = Some(Duration::from_millis(20));
        assert!(!skip_past(("it", limit), slow), "past the limit");
        assert!(
            skip_past(("it", None), slow),
            "waited for where a GPU is required"
        );
        let fails = |ran: &Ran| {
            ran.tell();
            panic!("a capture off the bake");
        };
        let long = Some(Duration::from_secs(60));
        let failed = std::panic::catch_unwind(|| skip_past(("it", long), fails));
        assert!(failed.is_err(), "a failure is no skip");
    }

    #[test]
    fn gpu_a_shader_has_run_only_once_the_gpu_is_idle() {
        use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
        let Some(r) = crate::test_gpu::headless_or_skip(4, 4) else {
            return;
        };
        let done = std::sync::Arc::new(AtomicBool::new(false));
        r.queue.submit([]);
        let finished = done.clone();
        (r.queue).on_submitted_work_done(move || finished.store(true, SeqCst));
        let (tell, told) = channel();
        Ran(tell).once_idle(&r.device);
        assert!(done.load(SeqCst), "told before the work was done");
        assert!(told.try_recv().is_ok());
    }
}
