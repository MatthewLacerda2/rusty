//! A thread that calls the device while frames go on. At exit the driver unmaps itself, under any
//! thread still in it, so the owner stops and joins its thread on drop.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use std::thread::{Builder, JoinHandle};

/// Never keep one in a `static` or leak it: only its drop ends the thread.
pub(crate) struct DeviceThread<J> {
    jobs: Option<Sender<J>>,
    stop: Stop,
    thread: Option<JoinHandle<()>>,
}

/// Whether the owner is being dropped. A job of several builds asks between them.
#[derive(Clone, Default)]
pub(crate) struct Stop(Arc<AtomicBool>);

impl Stop {
    pub(crate) fn asked(&self) -> bool {
        self.0.load(Relaxed)
    }
}

impl<J: Send + 'static> DeviceThread<J> {
    pub(crate) fn start(
        name: &str,
        mut work: impl FnMut(J, &Stop) + Send + 'static,
    ) -> io::Result<Self> {
        let (jobs, queued) = channel::<J>();
        let stop = Stop::default();
        let stopped = stop.clone();
        let thread = Builder::new().name(name.into()).spawn(move || {
            for job in queued {
                if stopped.asked() {
                    return;
                }
                work(job, &stopped);
            }
        })?;
        Ok(Self {
            jobs: Some(jobs),
            stop,
            thread: Some(thread),
        })
    }

    pub(crate) fn queue(&self, job: J) {
        if let Some(jobs) = &self.jobs {
            _ = jobs.send(job);
        }
    }

    /// No more jobs: the thread ends once it has worked off those queued.
    pub(crate) fn close(&mut self) {
        self.jobs = None;
    }
}

/// Waits for at most the build in progress; what is queued is dropped.
impl<J> Drop for DeviceThread<J> {
    fn drop(&mut self) {
        self.stop.0.store(true, Relaxed);
        self.jobs = None;
        if let Some(thread) = self.thread.take() {
            // A panic's hook already printed it.
            _ = thread.join();
        }
    }
}

#[cfg(test)]
#[path = "device_thread_tests.rs"]
mod tests;
