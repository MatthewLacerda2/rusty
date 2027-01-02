//! The renderer's faces into the capture target, then the prefilter into its slot.

use super::scratch::{face_view, Scratch};
use super::slicing::{step_faces, step_items, FACES, PREFILTER_STEPS};
use super::RealtimeProbes;
use crate::cubemap::CUBE_FORMAT;
use crate::faces::CubemapFace;
use crate::reflection_prefilter::mip_count;
use crate::reflection_probes::ProbeArray;
use crate::IblGpu;
use rusty_gpu::ops::CountedQueue as _;
use rusty_gpu::timing::GpuPass;

impl RealtimeProbes {
    /// Readies the capture target for a probe's faces, `size` texels: whether it held none of them,
    /// `None` if the probe is not realtime.
    pub fn open(&mut self, gpu: IblGpu, index: usize, size: u32) -> Option<bool> {
        let id = self.live(index)?.id;
        let scratch = match self.scratch.take() {
            Some(scratch) if scratch.size == size => scratch,
            _ => Scratch::new((gpu.device, gpu.writes.0), gpu.prefilter(), size),
        };
        let scratch = self.scratch.insert(scratch);
        let fresh = scratch.owner != Some(id);
        if fresh {
            (scratch.owner, scratch.done) = (Some(id), [false; FACES]);
        }
        Some(fresh)
    }

    /// `hdr` holds the face drawn mirrored.
    pub fn take_face(
        &mut self,
        gpu: IblGpu,
        encoder: &mut wgpu::CommandEncoder,
        (face, hdr): (CubemapFace, &wgpu::TextureView),
    ) {
        let scratch = self.scratch.as_mut().expect("`open` readied it");
        let out = face_view(&scratch.cube, 0, face as u32);
        let on = (gpu.device, encoder, gpu.timer);
        scratch.passes.mirror(on, (hdr, &out), scratch.size);
        scratch.done[face as usize] = true;
    }

    /// A test hook: the whole prefilter at once.
    #[doc(hidden)]
    pub fn finish(&mut self, gpu: IblGpu, array: &ProbeArray, index: usize) -> bool {
        let written = self.filter(gpu, array, index, 0..PREFILTER_STEPS);
        if let Some(back) = written {
            self.show(index, (back, 0, false), 0.0);
        }
        written.is_some()
    }

    /// The last step writes the back slot, else over the shown one: `Some(wrote the back)`.
    pub fn filter(
        &mut self,
        gpu: IblGpu,
        array: &ProbeArray,
        index: usize,
        steps: std::ops::Range<usize>,
    ) -> Option<bool> {
        let live = self.live(index).copied()?;
        let scratch = self.scratch.as_mut()?;
        let whole = scratch.owner == Some(live.id)
            && scratch.done == [true; FACES]
            && scratch.size == live.size;
        let back = live.paired.then(|| live.key(1 - live.shown));
        let back = back.and_then(|k| array.slot(&k, live.size));
        let shown = array.slot(&live.key(live.shown), live.size);
        let slot = back.or(shown).filter(|_| whole)?;
        let last = steps.end == PREFILTER_STEPS;
        record(gpu, array, scratch, (steps, last.then_some(slot)));
        last.then(|| {
            scratch.done = [false; FACES];
            back.is_some()
        })
    }
}

/// The pieces are the source chain's halving and one dispatch per rough mip, then, for a
/// BC6H array, the encode, a level's faces in a step after the one that filtered it.
fn record(
    gpu: IblGpu,
    array: &ProbeArray,
    scratch: &mut Scratch,
    (steps, slot): (std::ops::Range<usize>, Option<(u32, u32)>),
) {
    let (queue, timer) = (gpu.writes.0, gpu.timer);
    let prefilter = gpu.prefilter();
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    let levels = mip_count(scratch.size) as usize;
    for item in steps.clone().flat_map(|step| step_items(levels, step)) {
        match item.checked_sub(1) {
            None => (scratch.passes).halve(&mut encoder, &scratch.halves, timer),
            Some(mip) => {
                let pass = (&scratch.rough_pass, mip..mip + 1);
                let writes = timer.compute_writes(GpuPass::RealtimeProbes);
                prefilter.record_mips(&mut encoder, pass, writes);
            }
        }
    }
    let array = array.texture();
    if array.format() == CUBE_FORMAT {
        let on = (&mut encoder, timer);
        let faces = step_faces(scratch.size, steps);
        super::write::encode((gpu.device, queue), on, scratch, faces);
    }
    if let Some(slot) = slot {
        super::write::into_slot(&mut encoder, scratch, (array, slot));
    }
    queue.counted_submit([encoder.finish()]);
}
