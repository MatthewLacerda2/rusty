use std::cell::Cell;

use super::ops::{submit_seq, CountedQueue as _};

pub(crate) type Writes<'a> = (&'a wgpu::Queue, &'a Staging);

/// Texture bytes between two of `Staging`'s own submits: two 2048² BC7 textures with
/// mips (5.6 MB each), or one 2048² RGBA8 base level.
/// A test hook: `dev`'s memory tests bound staging by it.
pub const STAGING_BUDGET: u64 = 16 << 20;

/// Bounds the host memory `write_texture` stages until a submit, submitting past the budget.
pub(crate) struct Staging {
    device: wgpu::Device,
    since: Cell<u64>,
    seq: Cell<u64>,
    submitted: Cell<Option<wgpu::SubmissionIndex>>,
}

impl Staging {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        Self {
            device: device.clone(),
            since: Cell::new(0),
            seq: Cell::new(submit_seq()),
            submitted: Cell::new(None),
        }
    }

    pub(super) fn staged(&self, bytes: u64) {
        self.since.set(bytes);
        self.seq.set(submit_seq());
    }

    pub(super) fn make_room(&self, queue: &wgpu::Queue) -> u64 {
        if submit_seq() != self.seq.get() {
            return 0;
        }
        let staged = self.since.get();
        if staged < STAGING_BUDGET {
            return staged;
        }
        if let Some(last) = self.submitted.take() {
            let wait = wgpu::PollType::Wait {
                submission_index: Some(last),
                timeout: None,
            };
            if let Err(e) = self.device.poll(wait) {
                log::warn!("[Render] waiting for a texture upload failed: {e}");
            }
        }
        self.submitted.set(Some(queue.counted_submit([])));
        0
    }
}
