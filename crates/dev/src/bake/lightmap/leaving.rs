//! The workers of bakes dropped while the editor runs on. The frame that drops one never waits
//! for it; dropping this, as the editor does when it quits, does.

use std::thread::JoinHandle;

use super::job::{Encoded, LightmapBakeJob};

#[derive(Default)]
pub struct Leaving(Vec<JoinHandle<Encoded>>);

impl Leaving {
    /// Cancels `job` and keeps its worker until it stops.
    pub fn add(&mut self, job: LightmapBakeJob) {
        self.0.extend(job.into_worker());
    }

    /// Lets go of the workers that stopped, and of the scenes they hold.
    pub fn reap(&mut self) {
        for worker in self.0.extract_if(.., |w| w.is_finished()) {
            let _ = worker.join();
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Drop for Leaving {
    fn drop(&mut self) {
        for worker in self.0.drain(..) {
            let _ = worker.join();
        }
    }
}
