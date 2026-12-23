//! A realtime probe's update: faces into the capture target, then the prefilter into its slot.

use super::scratch::{face_view, Scratch};
use super::slicing::{step_faces, step_items, PREFILTER_STEPS};
use crate::gpu::ops::CountedQueue as _;
use crate::ibl::cubemap::CUBE_FORMAT;
use crate::ibl::cubemap_capture::{CaptureLens, CaptureSky};
use crate::ibl::reflection_prefilter::gpu::ProbePrefilter;
use crate::ibl::reflection_prefilter::mip_count;
use crate::timing::GpuPass;
use crate::{CubemapFace, Renderer};
use rusty_scene::{ReflectionProbe, Scene};

impl Renderer {
    #[cfg(test)]
    pub(crate) fn render_realtime_faces(
        &mut self,
        scene: &Scene,
        index: usize,
        faces: &[CubemapFace],
    ) -> bool {
        match self.bindable_probes(scene).get(index).cloned() {
            Some(probe) => self.capture_realtime_faces(scene, (index, &probe), faces),
            None => false,
        }
    }

    /// Faces another probe left in the capture target are dropped.
    pub(super) fn capture_realtime_faces(
        &mut self,
        scene: &Scene,
        (index, probe): (usize, &ReflectionProbe),
        faces: &[CubemapFace],
    ) -> bool {
        let Some(id) = self.realtime_probes.live(index).map(|l| l.id) else {
            return false;
        };
        let mut probe = probe.clone();
        probe.clamp_settings();
        let size = super::probe_size(&probe, scene.lighting_settings.reflections.resolution);
        let mut scratch = self.take_scratch(size);
        if scratch.owner != Some(id) {
            (scratch.owner, scratch.done) = (Some(id), [false; 6]);
        }
        let lens = CaptureLens {
            near: probe.near_clip,
            far: probe.far_clip,
            shadows: probe.shadows,
        };
        let Scratch {
            view,
            output,
            cube,
            passes,
            done,
            ..
        } = &mut scratch;
        let at = (probe.position, CaptureSky::Live(lens));
        self.capture_faces((view, output), scene, at, faces, |r, view, face| {
            let mut encoder = r.device.create_command_encoder(&Default::default());
            let hdr = &view.post_fx.scene_hdr.view;
            let out = face_view(cube, 0, face as u32);
            let on = (&r.device, &mut encoder, &r.gpu_timer);
            passes.mirror(on, (hdr, &out), size);
            r.queue.counted_submit([encoder.finish()]);
            done[face as usize] = true;
        });
        self.realtime_probes.scratch = Some(scratch);
        true
    }

    /// The whole prefilter at once. False with a face missing or no slot.
    #[cfg(test)]
    pub(crate) fn finish_realtime_probe(&mut self, index: usize) -> bool {
        let written = self.filter_realtime_cube(index, 0..PREFILTER_STEPS);
        if let Some(back) = written {
            self.realtime_probes.show(index, (back, 0, false), 0.0);
        }
        written.is_some()
    }

    /// The last step writes the back slot, else over the shown one: `Some(wrote the back)`.
    pub(super) fn filter_realtime_cube(
        &mut self,
        index: usize,
        steps: std::ops::Range<usize>,
    ) -> Option<bool> {
        let live = self.realtime_probes.live(index).copied()?;
        let mut scratch = self.realtime_probes.scratch.take()?;
        let whole = scratch.owner == Some(live.id)
            && scratch.done == [true; 6]
            && scratch.size == live.size;
        let back = live.paired.then(|| live.key(1 - live.shown));
        let back = back.and_then(|k| self.reflection_probes.slot(&k, live.size));
        let shown = self
            .reflection_probes
            .slot(&live.key(live.shown), live.size);
        let target = back.or(shown).filter(|_| whole);
        let written = target.and_then(|slot| {
            let last = steps.end == PREFILTER_STEPS;
            self.aside(|r| r.record_prefilter(&mut scratch, steps, last.then_some(slot)));
            last.then(|| {
                scratch.done = [false; 6];
                back.is_some()
            })
        });
        self.realtime_probes.scratch = Some(scratch);
        written
    }

    /// The pieces are the source chain's halving and one dispatch per rough mip, then, for a
    /// BC6H array, the encode, a level's faces in a step after the one that filtered it.
    fn record_prefilter(
        &mut self,
        scratch: &mut Scratch,
        steps: std::ops::Range<usize>,
        slot: Option<(u32, u32)>,
    ) {
        let prefilter = self.prefilter();
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let levels = mip_count(scratch.size) as usize;
        for item in steps.clone().flat_map(|step| step_items(levels, step)) {
            match item.checked_sub(1) {
                None => (scratch.passes).halve(&mut encoder, &scratch.halves, &self.gpu_timer),
                Some(mip) => {
                    let pass = (&scratch.rough_pass, mip..mip + 1);
                    let writes = self.gpu_timer.compute_writes(GpuPass::RealtimeProbes);
                    prefilter.record_mips(&mut encoder, pass, writes);
                }
            }
        }
        let array = self.reflection_probes.texture();
        if array.format() == CUBE_FORMAT {
            let gpu = (&self.device, &self.queue);
            let on = (&mut encoder, &self.gpu_timer);
            super::write::encode(gpu, on, scratch, step_faces(scratch.size, steps));
        }
        if let Some(slot) = slot {
            super::write::into_slot(&mut encoder, scratch, (array, slot));
        }
        self.queue.counted_submit([encoder.finish()]);
    }

    pub(crate) fn prefilter(&self) -> &ProbePrefilter {
        (self.probe_prefilter).get_or_init(|| ProbePrefilter::new(&self.device))
    }

    fn take_scratch(&mut self, size: u32) -> Scratch {
        match self.realtime_probes.scratch.take() {
            Some(scratch) if scratch.size == size => scratch,
            _ => Scratch::new((&self.device, &self.queue), self.prefilter(), size),
        }
    }
}
