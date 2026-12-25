use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, OnceLock};

use super::super::ssil::{Drawn, SsilPipelines};
use super::super::Facing;

type Twin = (Arc<SsilPipelines>, Drawn, Facing);

/// Builds, on a thread of its own, the SSIL twin of each authored pipeline a frame draws with, so
/// SSIL turned on mid-game compiles nothing a frame waits for.
#[derive(Default)]
pub(super) struct SsilTwins(OnceLock<Option<Sender<Twin>>>);

impl SsilTwins {
    pub(super) fn follow(&self, set: &Arc<SsilPipelines>, drawn: Drawn, facing: Facing) {
        if !set.first_ask(drawn, facing) {
            return;
        }
        if let Some(tx) = self.0.get_or_init(worker) {
            _ = tx.send((Arc::clone(set), drawn, facing));
        }
    }

    #[cfg(test)]
    pub(super) fn idle(&self) -> bool {
        self.0.get().is_none()
    }
}

fn worker() -> Option<Sender<Twin>> {
    let (tx, rx) = channel::<Twin>();
    let build = move || {
        for (set, drawn, facing) in rx {
            set.get(drawn, facing);
        }
    };
    let thread = std::thread::Builder::new().name("ssil-twins".into());
    match thread.spawn(build) {
        Ok(_) => Some(tx),
        Err(e) => {
            log::warn!("[Render] no thread for SSIL's pipelines ({e}); compiling in the frame");
            None
        }
    }
}
