//! A realtime probe's faces, rendered for [`rusty_ibl::realtime`].

pub(crate) use rusty_ibl::realtime::*;

use glam::Vec3;

use crate::gpu::textures::compressed::gpu_bytes;
use crate::ibl::cubemap_capture::{CaptureLens, CaptureSky};
use crate::ibl::faces::CubemapFace;
use crate::timing::GpuPass;
use crate::{RenderView, Renderer, OFFSCREEN_FORMAT};
use rusty_scene::{ReflectionProbe, Scene};

impl Renderer {
    /// Before placement, which reads the fades.
    pub(crate) fn follow_realtime_probes(&mut self, scene: &Scene) {
        if self.is_aside() {
            return;
        }
        let probes = self.bindable_probes(scene);
        self.realtime_probes.follow(scene, &probes);
        if self.realtime_probes.is_empty() {
            self.probe_view = None;
        }
    }

    pub(crate) fn refresh_realtime_probes(&mut self, scene: &Scene, camera_pos: Vec3) {
        if self.is_aside() {
            return;
        }
        let Some(asked) = self.realtime_probes.asked(scene) else {
            return;
        };
        let frame = Refresh {
            scene,
            probes: &self.bindable_probes(scene),
            eye: camera_pos,
            budget: self.quality.realtime_reflection_probes,
        };
        let mut spent = self.realtime_probes.begin(&frame, &asked);
        loop {
            let resumes = (self.realtime_probes).resumes_faces(&frame, &self.reflection_probes);
            if resumes && self.capture_shadows_tore(scene) {
                self.realtime_probes.start_over();
            }
            let array = &self.reflection_probes;
            let Some(step) = self.realtime_probes.next_step(&frame, array, &mut spent) else {
                break;
            };
            let charged = self.gpu_timer.charge(Some(GpuPass::RealtimeProbes));
            self.capture_realtime_faces(scene, (step.index(), &step.probe), step.faces);
            self.gpu_timer.charge(charged);
            let more = self.aside(|r| {
                let on = (&frame, &r.reflection_probes);
                (r.realtime_probes).advance(ibl_gpu!(r), on, &mut spent, step)
            });
            if !more {
                break;
            }
        }
        (self.realtime_probes).end(&frame, &self.reflection_probes, &spent);
        if spent.shown {
            self.update_reflection_probes(scene, camera_pos);
        }
    }

    /// False if the probe is not realtime.
    fn capture_realtime_faces(
        &mut self,
        scene: &Scene,
        (index, probe): (usize, &ReflectionProbe),
        faces: &[CubemapFace],
    ) -> bool {
        if faces.is_empty() {
            return true;
        }
        let mut probe = probe.clone();
        probe.clamp_settings();
        let size = probe_size(&probe, scene.lighting_settings.reflections.resolution);
        let Some(fresh) = self.realtime_probes.open(ibl_gpu!(self), index, size) else {
            return false;
        };
        if fresh {
            self.begin_capture_shadows();
        }
        let held = (self.probe_view.take()).filter(|view| view.size().width == size);
        let mut view = held
            .unwrap_or_else(|| RenderView::targetless(&self.device, OFFSCREEN_FORMAT, size, size));
        let lens = CaptureLens {
            near: probe.near_clip,
            far: probe.far_clip,
            shadows: probe.shadows,
        };
        let at = (probe.position, CaptureSky::Live(lens));
        self.capture_faces(
            &mut view,
            scene,
            at,
            faces,
            |r, view, face, mut commands| {
                let drawn = (face, &view.post_fx.scene_hdr.view);
                (r.realtime_probes).take_face(ibl_gpu!(r), commands.encoder(), drawn);
                commands.send();
            },
        );
        self.probe_view = Some(view);
        true
    }

    /// Bytes, leaving out the view's post-effect targets, which a capture never runs.
    pub(crate) fn realtime_probe_bytes(&self) -> u64 {
        let view = (self.probe_view.as_ref()).map_or(0, |view| {
            let targets = [&view.post_fx.scene_hdr.texture, &view.depth_texture];
            targets.iter().map(|t| gpu_bytes(t)).sum()
        });
        self.realtime_probes.gpu_bytes() + view
    }

    /// The editor saw activity: what an every-frame probe shows may be out of date.
    pub fn mark_realtime_probes(&mut self) {
        self.realtime_probes.mark();
    }

    /// Whether the last refresh left a realtime probe's cube to draw, read once.
    pub fn take_realtime_probes_owed(&mut self) -> bool {
        self.realtime_probes.take_owed()
    }
}

#[cfg(test)]
impl Renderer {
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

    fn finish_realtime_probe(&mut self, index: usize) -> bool {
        self.aside(|r| (r.realtime_probes).finish(ibl_gpu!(r), &r.reflection_probes, index))
    }

    fn filter_realtime_cube(
        &mut self,
        index: usize,
        steps: std::ops::Range<usize>,
    ) -> Option<bool> {
        let array = &self.reflection_probes;
        (self.realtime_probes).filter(ibl_gpu!(self), array, index, steps)
    }
}

#[cfg(test)]
#[path = "asked_tests.rs"]
mod asked_tests;
#[cfg(test)]
#[path = "baked_tests.rs"]
mod baked_tests;
#[cfg(test)]
#[path = "budget_tests.rs"]
mod budget_tests;
#[cfg(test)]
#[path = "capture_tests.rs"]
mod capture_tests;
#[cfg(test)]
#[path = "dark_tests.rs"]
mod dark_tests;
#[cfg(test)]
#[path = "face_tests.rs"]
mod face_tests;
#[cfg(test)]
#[path = "fade_tests.rs"]
mod fade_tests;
#[cfg(test)]
#[path = "held_tests.rs"]
mod held_tests;
#[cfg(test)]
mod kept_shadow_tests;
#[cfg(test)]
#[path = "mode_tests.rs"]
mod mode_tests;
#[cfg(test)]
#[path = "owed_tests.rs"]
mod owed_tests;
#[cfg(test)]
#[path = "own_shadow_tests.rs"]
mod own_shadow_tests;
#[cfg(test)]
#[path = "rebuilt_tests.rs"]
mod rebuilt_tests;
#[cfg(test)]
#[path = "room_tests.rs"]
mod room_tests;
#[cfg(test)]
#[path = "shadow_tests.rs"]
mod shadow_tests;
#[cfg(test)]
#[path = "shift_tests.rs"]
mod shift_tests;
#[cfg(test)]
#[path = "slice_tests.rs"]
mod slice_tests;
