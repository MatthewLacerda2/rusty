//! Each frame: which probes are realtime, which are due, and what the budget lets them do.

use glam::Vec3;

use super::slicing::{allowance, Job, FACES, FACE_COST, PREFILTER_STEPS};
use super::{Live, RealtimeProbes};
use crate::timing::GpuPass;
use crate::{CubemapFace, Renderer};
use rusty_scene::{ReflectionProbe, RefreshMode, Scene, SceneId, TimeSlicing};

/// A change wakes every probe, as Unity's `Awake`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Wake {
    scene: SceneId,
    playing: bool,
    probes: usize,
}

impl RealtimeProbes {
    /// A load drops the cubes; Play and Stop keep them; all restart the update.
    fn follow(&mut self, wake: Wake, probes: &[ReflectionProbe]) {
        if let Some(woke) = self.woke.filter(|&w| w != wake) {
            if (woke.scene, woke.playing) != (wake.scene, wake.playing) {
                self.job = None;
            }
            if let Some(job) = &mut self.job {
                job.outdated = true;
            }
            for live in &mut self.live {
                (live.rendered, live.fade) = (false, None);
                if woke.scene != wake.scene {
                    live.ready = [false; 2];
                }
            }
        }
        self.woke = Some(wake);
        let realtime: Vec<(usize, u64)> = (probes.iter().enumerate())
            .filter(|(_, p)| p.is_realtime())
            .map(|(i, p)| (i, p.id.get()))
            .collect();
        self.set(&realtime);
    }

    fn next(
        &self,
        probes: &[ReflectionProbe],
        eye: Vec3,
        open: impl Fn(&Live) -> bool,
    ) -> Option<usize> {
        let near = |i: usize| {
            let p = probes.get(i)?;
            Some((p.volume_distance_sq(eye), p.position.distance_squared(eye)))
        };
        (self.live.iter())
            .filter(|l| l.fade.is_none() && open(l))
            .filter_map(|l| Some((l.since?, near(l.index)?, l.index)))
            .min_by(|a, b| {
                (a.0.cmp(&b.0))
                    .then(a.1 .0.total_cmp(&b.1 .0))
                    .then(a.1 .1.total_cmp(&b.1 .1))
                    .then(a.2.cmp(&b.2))
            })
            .map(|(.., index)| index)
    }
}

/// A lost cube renders again.
pub(crate) fn due(mode: RefreshMode, rendered: bool, shown: bool, asked: bool) -> bool {
    match mode {
        RefreshMode::EveryFrame => true,
        RefreshMode::OnAwake => asked || !rendered || !shown,
        RefreshMode::ViaScripting => asked || (rendered && !shown),
    }
}

impl Renderer {
    /// Before placement, which reads the fades.
    pub(crate) fn follow_realtime_probes(&mut self, scene: &Scene) {
        if self.is_aside() {
            return;
        }
        let probes = self.bindable_probes(scene);
        let wake = Wake {
            scene: scene.id(),
            playing: scene.is_playing(),
            probes: probes.len(),
        };
        self.realtime_probes.follow(wake, &probes);
        (self.realtime_probes).advance(scene.ui_time, scene.is_playing());
    }

    pub(crate) fn refresh_realtime_probes(&mut self, scene: &Scene, camera_pos: Vec3) {
        if self.is_aside() {
            return;
        }
        let set = &scene.reflection_probes;
        let asked = set.renders.waiting();
        for &local in &asked {
            if !set.probes.get(local).is_some_and(|p| p.is_realtime()) {
                set.renders.finish(local); // gone or baked: nothing to wait for
            }
        }
        self.realtime_probes.stats = Default::default();
        if self.realtime_probes.live.is_empty() {
            return;
        }
        let probes = self.bindable_probes(scene);
        self.mark_due(scene, &probes, &asked);
        let budget = self.quality.realtime_reflection_probes;
        let mut worked = Vec::new();
        let mut shown = false;
        if budget.active {
            let units = budget.faces_per_frame.saturating_mul(FACE_COST);
            shown = self.spend(scene, (&probes, camera_pos), units, &mut worked);
        } else {
            self.realtime_probes.job = None;
        }
        // A non-resident probe waits for no budget.
        let waits = |l: &&Live| {
            l.since.is_some()
                && l.fade.is_none()
                && !worked.contains(&l.index)
                && self.holds_slot(l)
        };
        let waiting = self.realtime_probes.live.iter().filter(waits).count();
        self.realtime_probes.stats.waiting = waiting as u32;
        self.realtime_probes.owed =
            budget.active && budget.faces_per_frame > 0 && self.owes_a_cube(&probes);
        self.realtime_probes.stats.pending = budget.active
            && budget.faces_per_frame > 0
            && (self.realtime_probes.job.is_some() || waiting > 0);
        if shown {
            self.update_reflection_probes(scene, camera_pos);
        }
    }

    fn mark_due(&mut self, scene: &Scene, probes: &[ReflectionProbe], asked: &[usize]) {
        let offset = scene.own_reflection_offset();
        let frame = self.realtime_probes.frame + 1;
        self.realtime_probes.frame = frame;
        for live in &mut self.realtime_probes.live {
            let Some(probe) = probes.get(live.index) else {
                continue;
            };
            let asked = (live.index.checked_sub(offset)).is_some_and(|l| asked.contains(&l));
            let shown = live.ready[live.shown];
            live.since = due(probe.refresh_mode, live.rendered, shown, asked)
                .then(|| live.since.unwrap_or(frame));
        }
    }

    fn spend(
        &mut self,
        scene: &Scene,
        (probes, camera_pos): (&[ReflectionProbe], Vec3),
        mut units: u32,
        worked: &mut Vec<usize>,
    ) -> bool {
        let mut shown = false;
        loop {
            let Some(mut job) = self.job_in_progress(scene, probes, camera_pos, units, worked)
            else {
                return shown;
            };
            let Some(probe) = probes.get(job.index) else {
                return shown;
            };
            let slicing = probe.time_slicing;
            let left = (FACES - job.faces, PREFILTER_STEPS - job.steps);
            let (faces, steps) = allowance(slicing, left, units);
            if faces + steps == 0 {
                self.realtime_probes.job = Some(job);
                return shown;
            }
            units -= faces as u32 * FACE_COST + steps as u32;
            worked.push(job.index);
            let charged = self.gpu_timer.charge(Some(GpuPass::RealtimeProbes));
            self.render_job_faces(scene, &mut job, faces);
            self.gpu_timer.charge(charged);
            let written = match steps {
                0 => None,
                _ => self.filter_realtime_cube(job.index, job.steps..job.steps + steps),
            };
            job.steps += steps;
            if !job.done() {
                self.realtime_probes.job = Some(job);
                return shown;
            }
            let Some(back) = written else {
                continue; // no slot to write into: it stays due
            };
            let flickers = probe.refresh_mode == RefreshMode::EveryFrame
                && slicing == TimeSlicing::NoTimeSlicing;
            let fade = match flickers || !scene.is_playing() {
                true => 0.0,
                false => probe.fade_time,
            };
            let again = job.outdated && probe.refresh_mode == RefreshMode::OnAwake;
            self.realtime_probes
                .show(job.index, (back, job.began, again), fade);
            if let Some(local) = job.index.checked_sub(scene.own_reflection_offset()) {
                scene
                    .reflection_probes
                    .renders
                    .finish_through(local, job.through);
            }
            shown = true;
        }
    }

    /// The one under way if its probe kept size and slots, else a new one.
    fn job_in_progress(
        &mut self,
        scene: &Scene,
        probes: &[ReflectionProbe],
        camera_pos: Vec3,
        units: u32,
        worked: &[usize],
    ) -> Option<Job> {
        let default = scene.lighting_settings.reflections.resolution;
        let size_of = |i: usize| probes.get(i).map(|p| super::probe_size(p, default));
        if let Some(mut job) = self.realtime_probes.job.take() {
            let holds = (self.realtime_probes.live(job.index)).is_some_and(|l| self.holds_slot(l));
            if holds && size_of(job.index) == Some(job.size) {
                // At no face too: one started over keeps its tiles.
                if job.faces < FACES && self.capture_shadows_tore(scene) {
                    job.faces = 0;
                }
                return Some(job);
            }
        }
        if units < FACE_COST {
            return None;
        }
        let open = |l: &Live| !worked.contains(&l.index) && self.holds_slot(l);
        let index = self.realtime_probes.next(probes, camera_pos, open)?;
        if let Some(scratch) = &mut self.realtime_probes.scratch {
            scratch.owner = None;
        }
        Some(Job {
            index,
            size: size_of(index)?,
            probe: probes[index].clone(),
            origin: scene.loaded.origin.offset_f32(),
            faces: 0,
            steps: 0,
            through: scene.reflection_probes.renders.issued(),
            began: self.realtime_probes.frame,
            outdated: false,
        })
    }

    fn render_job_faces(&mut self, scene: &Scene, job: &mut Job, faces: usize) {
        if faces == 0 {
            return;
        }
        let mut probe = job.probe.clone();
        probe.position += job.origin - scene.loaded.origin.offset_f32();
        let next = &CubemapFace::ALL[job.faces..job.faces + faces];
        if self.capture_realtime_faces(scene, (job.index, &probe), next) {
            job.faces += faces;
            self.realtime_probes.stats.faces += faces as u32;
        }
    }

    pub(super) fn holds_slot(&self, live: &Live) -> bool {
        let slot = |half: usize| self.reflection_probes.slot(&live.key(half), live.size);
        slot(live.shown).is_some() || (live.paired && slot(1 - live.shown).is_some())
    }
}

#[cfg(test)]
mod tests {
    use super::due;
    use rusty_scene::RefreshMode::{EveryFrame, OnAwake, ViaScripting};

    #[test]
    fn each_refresh_mode_renders_when_unity_does() {
        let cases = [
            (EveryFrame, true, true, false, true),
            (OnAwake, false, false, false, true),
            (OnAwake, true, true, false, false),
            (OnAwake, true, false, false, true),
            (OnAwake, true, true, true, true),
            (ViaScripting, false, false, false, false),
            (ViaScripting, true, true, false, false),
            (ViaScripting, true, true, true, true),
            (ViaScripting, false, false, true, true),
            (ViaScripting, true, false, false, true),
        ];
        for (mode, rendered, shown, asked, want) in cases {
            let got = due(mode, rendered, shown, asked);
            assert_eq!(got, want, "{mode:?}, {rendered}, {shown}, {asked}");
        }
    }
}
