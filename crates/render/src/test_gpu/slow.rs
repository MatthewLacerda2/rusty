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

/// Runs `test`, which tells its argument once the shader has run. Past `limit` it prints the skip
/// (`success-output` in `.config/nextest.toml`) and ends a process of its own. `None` waits.
pub(crate) fn skip_past(
    (what, limit): (&str, Option<Duration>),
    test: impl FnOnce(&Ran) + Send + 'static,
) {
    if ran_within(limit, test) {
        return;
    }
    eprintln!(
        "[gpu] SKIPPED: {what} is not tested here, this driver did not compile its \
         shader in {:?}; {}=1 waits for it, as CI does",
        limit.unwrap_or_default(),
        crate::REQUIRE_GPU_ENV
    );
    if rusty_test_support::process::is_own() {
        // SAFETY: `_exit` takes no pointer and never returns. It runs no exit handler: the
        // driver's would free what its thread still compiles with, a SIGSEGV after the pass.
        unsafe { libc::_exit(0) }
    }
}

/// Past `limit`, false, with `test` left running.
fn ran_within(limit: Option<Duration>, test: impl FnOnce(&Ran) + Send + 'static) -> bool {
    let (tell, ran) = channel();
    let run = std::thread::spawn(move || test(&Ran(tell)));
    let waited = limit.map(|limit| ran.recv_timeout(limit));
    if let Some(Err(RecvTimeoutError::Timeout)) = waited {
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
        assert!(!ran_within(limit, slow), "past the limit");
        assert!(ran_within(None, slow), "waited for where a GPU is required");
        let fails = |ran: &Ran| {
            ran.tell();
            panic!("a capture off the bake");
        };
        let long = Some(Duration::from_secs(60));
        let failed = std::panic::catch_unwind(|| ran_within(long, fails));
        assert!(failed.is_err(), "a failure is no skip");
    }

    /// Set on the child that skips.
    const SKIPS: &str = "RUSTY_TEST_SKIPS";

    #[test]
    fn a_skip_runs_no_exit_handler_under_a_shader_still_compiling() {
        extern "C" fn driver_torn_down() {
            // SAFETY: as in `skip_past`.
            unsafe { libc::_exit(7) }
        }
        if std::env::var_os(SKIPS).is_some() {
            // SAFETY: the handler never unwinds.
            let hooked = unsafe { libc::atexit(driver_torn_down) };
            assert_eq!(hooked, 0);
            let compiles = |_: &Ran| std::thread::sleep(Duration::from_secs(60));
            return skip_past(("it", Some(Duration::from_millis(20))), compiles);
        }
        let test = std::thread::current().name().expect("named").to_owned();
        let (mode, own) = rusty_test_support::process::NEXTEST_MODE;
        // lint: allow(subprocess) re-runs this test binary as a child
        let out = std::process::Command::new(std::env::current_exe().expect("test binary"))
            .args([&test, "--exact", "--nocapture"])
            .env(SKIPS, "1")
            .env(mode, own)
            .output()
            .expect("the test binary runs");
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(said.contains("[gpu] SKIPPED: it"), "{said}");
        assert_eq!(out.status.code(), Some(0), "the driver was torn down");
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
