//! An update, a step at a time.

use super::refresh::{Refresh, Spending};
use super::slicing::{allowance, Job, FACES, FACE_COST, PREFILTER_STEPS};
use super::{Live, RealtimeProbes};
use crate::faces::CubemapFace;
use crate::reflection_probes::ProbeArray;
use crate::IblGpu;
use rusty_scene::{ReflectionProbe, RefreshMode, TimeSlicing};

/// One step of an update: the renderer draws `faces` of `probe`, then [`RealtimeProbes::advance`]
/// filters what is due.
pub struct Step {
    job: Job,
    pub probe: ReflectionProbe,
    pub faces: &'static [CubemapFace],
    filters: usize,
}

impl Step {
    pub fn index(&self) -> usize {
        self.job.index
    }
}

impl RealtimeProbes {
    /// Whether the next step adds to faces drawn before: [`Self::start_over`] if they went stale.
    pub fn resumes_faces(&self, frame: &Refresh, array: &ProbeArray) -> bool {
        // At no face too: one started over keeps its tiles.
        let drawing = |job: &&Job| frame.budget.active && job.faces < FACES;
        (self.job.as_ref().filter(drawing)).is_some_and(|job| self.goes_on(job, frame, array))
    }

    pub fn start_over(&mut self) {
        if let Some(job) = &mut self.job {
            job.faces = 0;
        }
    }

    /// The next step the budget affords; `None` ends the refresh.
    pub fn next_step(
        &mut self,
        frame: &Refresh,
        array: &ProbeArray,
        spent: &mut Spending,
    ) -> Option<Step> {
        if !frame.budget.active {
            return None;
        }
        let job = self.job_in_progress(frame, array, spent)?;
        let now = frame.probes.get(job.index)?;
        let left = (FACES - job.faces, PREFILTER_STEPS - job.steps);
        let (faces, filters) = allowance(now.time_slicing, left, spent.units);
        if faces + filters == 0 {
            self.job = Some(job);
            return None;
        }
        spent.units -= faces as u32 * FACE_COST + filters as u32;
        spent.worked.push(job.index);
        let mut probe = job.probe.clone();
        probe.position += job.origin - frame.scene.loaded.origin.offset_f32();
        Some(Step {
            faces: &CubemapFace::ALL[job.faces..job.faces + faces],
            probe,
            job,
            filters,
        })
    }

    /// After `step`'s faces were drawn. False ends the refresh.
    pub fn advance(
        &mut self,
        gpu: IblGpu,
        (frame, array): (&Refresh, &ProbeArray),
        spent: &mut Spending,
        step: Step,
    ) -> bool {
        let (mut job, filters) = (step.job, step.filters);
        job.faces += step.faces.len();
        self.stats.faces += step.faces.len() as u32;
        let written = match filters {
            0 => None,
            _ => self.filter(gpu, array, job.index, job.steps..job.steps + filters),
        };
        job.steps += filters;
        if !job.done() {
            self.job = Some(job);
            return false;
        }
        let Some(back) = written else {
            return true; // no slot: it stays due
        };
        let (scene, probe) = (frame.scene, &frame.probes[job.index]);
        let flickers = probe.refresh_mode == RefreshMode::EveryFrame
            && probe.time_slicing == TimeSlicing::NoTimeSlicing;
        let fade = match flickers || !scene.is_playing() {
            true => 0.0,
            false => probe.fade_time,
        };
        let again = job.outdated && probe.refresh_mode == RefreshMode::OnAwake;
        self.show(job.index, (back, job.began, again), fade);
        if let Some(local) = job.index.checked_sub(scene.own_reflection_offset()) {
            (scene.reflection_probes.renders).finish_through(local, job.through);
        }
        spent.shown = true;
        true
    }

    /// Its probe kept its size and slots.
    fn goes_on(&self, job: &Job, frame: &Refresh, array: &ProbeArray) -> bool {
        let holds = (self.live(job.index)).is_some_and(|live| array.holds(live));
        holds && frame.size_of(job.index) == Some(job.size)
    }

    /// The one under way, else a new one.
    fn job_in_progress(
        &mut self,
        frame: &Refresh,
        array: &ProbeArray,
        spent: &Spending,
    ) -> Option<Job> {
        if let Some(job) = self.job.take() {
            if self.goes_on(&job, frame, array) {
                return Some(job);
            }
        }
        if spent.units < FACE_COST {
            return None;
        }
        let open = |l: &Live| !spent.worked.contains(&l.index) && array.holds(l);
        let index = self.next(frame.probes, frame.eye, open)?;
        if let Some(scratch) = &mut self.scratch {
            scratch.owner = None;
        }
        Some(Job {
            index,
            size: frame.size_of(index)?,
            probe: frame.probes[index].clone(),
            origin: frame.scene.loaded.origin.offset_f32(),
            faces: 0,
            steps: 0,
            through: frame.scene.reflection_probes.renders.issued(),
            began: self.frame,
            outdated: false,
        })
    }
}
