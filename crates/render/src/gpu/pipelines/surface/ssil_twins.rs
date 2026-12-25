use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, OnceLock};

use super::super::ssil::Drawn;
use super::super::Facing;
use super::SurfacePipelines;

/// Which of a shader's opaque pipelines a batch draws with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct OpaqueDraw {
    pub ssil: bool,
    pub drawn: Drawn,
}

/// A bit per opaque pipeline of a shader, set once its build is queued.
#[derive(Default)]
pub(crate) struct Asked(AtomicU64);

impl Asked {
    fn bit(draw: OpaqueDraw, facing: Facing) -> u64 {
        let (targets, primed) = draw.drawn;
        let set = (targets as usize * 2 + usize::from(primed)) * 2 + usize::from(draw.ssil);
        1 << (set * Facing::ALL.len() + facing as usize)
    }

    fn first(&self, draw: OpaqueDraw, facing: Facing) -> bool {
        let bit = Self::bit(draw, facing);
        self.0.load(Relaxed) & bit == 0 && self.0.fetch_or(bit, Relaxed) & bit == 0
    }

    #[cfg(test)]
    pub(super) fn has(&self, draw: OpaqueDraw, facing: Facing) -> bool {
        self.0.load(Relaxed) & Self::bit(draw, facing) != 0
    }
}

type Twin = (Arc<SurfacePipelines>, OpaqueDraw, Facing);

/// Builds, on a thread of its own, what each authored pipeline a frame draws with would be
/// replaced by were that camera's SSIL switched, on or off, and nothing else changed. A switch
/// that comes before the thread is done waits for it, or builds in the frame.
#[derive(Default)]
pub(super) struct SsilTwins(OnceLock<Option<Sender<Twin>>>);

impl SsilTwins {
    pub(super) fn follow(&self, of: &Arc<SurfacePipelines>, twin: OpaqueDraw, facing: Facing) {
        if !of.asked.first(twin, facing) {
            return;
        }
        if let Some(tx) = self.0.get_or_init(worker) {
            _ = tx.send((Arc::clone(of), twin, facing));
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
        for (of, twin, facing) in rx {
            of.opaque(twin).get(facing);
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
