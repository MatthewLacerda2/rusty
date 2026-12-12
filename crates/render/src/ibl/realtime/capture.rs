//! A realtime probe's update: faces into the capture target, then all six into its back slot.

use super::scratch::{face_view, Scratch};
use crate::gpu::ops::CountedQueue as _;
use crate::ibl::cubemap_capture::{CaptureLens, CaptureSky};
use crate::ibl::reflection_prefilter::gpu::ProbePrefilter;
use crate::{CubemapFace, Renderer};
use rusty_scene::Scene;

impl Renderer {
    /// Faces another probe left in the capture target are dropped.
    pub(crate) fn render_realtime_faces(
        &mut self,
        scene: &Scene,
        index: usize,
        faces: &[CubemapFace],
    ) -> bool {
        if self.realtime_probes.live(index).is_none() {
            return false;
        }
        let Some(mut probe) = self.bindable_probes(scene).get(index).cloned() else {
            return false;
        };
        probe.clamp_settings();
        let size = super::probe_size(&probe, scene.lighting_settings.reflections.resolution);
        let mut scratch = self.take_scratch(size);
        if scratch.owner != Some(index) {
            (scratch.owner, scratch.done) = (Some(index), [false; 6]);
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
            passes.mirror((&r.device, &mut encoder), (hdr, &out), size);
            r.queue.counted_submit([encoder.finish()]);
            done[face as usize] = true;
        });
        self.realtime_probes.scratch = Some(scratch);
        true
    }

    /// False, writing nothing, while a face is missing or the back cube holds no slot.
    pub(crate) fn finish_realtime_probe(&mut self, index: usize) -> bool {
        let Some(live) = self.realtime_probes.live(index).copied() else {
            return false;
        };
        let back = live.key(1 - live.shown);
        let Some(mut scratch) = self.realtime_probes.scratch.take() else {
            return false;
        };
        let whole =
            scratch.owner == Some(index) && scratch.done == [true; 6] && scratch.size == live.size;
        let slot = (self.reflection_probes.slot(&back, scratch.size)).filter(|_| whole);
        if let Some(slot) = slot {
            self.aside(|r| r.write_realtime_cube(&mut scratch, slot));
            self.realtime_probes.show_back(index);
            scratch.done = [false; 6];
        }
        self.realtime_probes.scratch = Some(scratch);
        slot.is_some()
    }

    fn write_realtime_cube(&mut self, scratch: &mut Scratch, slot: (u32, u32)) {
        let prefilter = self.prefilter();
        let mut encoder = self.device.create_command_encoder(&Default::default());
        scratch.passes.halve(&mut encoder, &scratch.halves);
        prefilter.record(&mut encoder, &scratch.rough_pass);
        let array = self.reflection_probes.texture();
        let gpu = (&self.device, &self.queue);
        super::write::into_slot(gpu, &mut encoder, scratch, (array, slot));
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
