//! Each frame: which probes are realtime, which are due, and what the budget lets them do.

use glam::Vec3;

use super::slicing::FACE_COST;
use super::{Live, RealtimeProbes};
use crate::reflection_probes::ProbeArray;
use rusty_core::settings::quality::RealtimeReflectionProbes;
use rusty_scene::{ReflectionProbe, RefreshMode, Scene, SceneId};

/// A change wakes every probe, as Unity's `Awake`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Wake {
    scene: SceneId,
    playing: bool,
    probes: usize,
}

impl RealtimeProbes {
    /// A load drops the cubes; Play and Stop keep them; all restart the update.
    fn wake(&mut self, wake: Wake, probes: &[ReflectionProbe]) {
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

    pub(super) fn next(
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
fn due(mode: RefreshMode, rendered: bool, shown: bool, asked: bool) -> bool {
    match mode {
        RefreshMode::EveryFrame => true,
        RefreshMode::OnAwake => asked || !rendered || !shown,
        RefreshMode::ViaScripting => asked || (rendered && !shown),
    }
}

#[derive(Clone, Copy)]
pub struct Refresh<'a> {
    pub scene: &'a Scene,
    /// An `index` is of these.
    pub probes: &'a [ReflectionProbe],
    pub eye: Vec3,
    pub budget: RealtimeReflectionProbes,
}

/// A frame's budget.
pub struct Spending {
    pub(super) units: u32,
    pub(super) worked: Vec<usize>,
    /// Place the probes again.
    pub shown: bool,
}

impl RealtimeProbes {
    /// Before placement, which reads the fades.
    pub fn follow(&mut self, scene: &Scene, probes: &[ReflectionProbe]) {
        let wake = Wake {
            scene: scene.id(),
            playing: scene.is_playing(),
            probes: probes.len(),
        };
        self.wake(wake, probes);
        self.tick(scene.ui_time, scene.is_playing());
    }

    /// The renders asked for and not done, `None` with no realtime probe.
    pub fn asked(&mut self, scene: &Scene) -> Option<Vec<usize>> {
        let set = &scene.reflection_probes;
        let asked = set.renders.waiting();
        for &local in &asked {
            if !set.probes.get(local).is_some_and(|p| p.is_realtime()) {
                set.renders.finish(local); // gone or baked: nothing to wait for
            }
        }
        self.stats = Default::default();
        (!self.live.is_empty()).then_some(asked)
    }

    pub fn begin(&mut self, frame: &Refresh, asked: &[usize]) -> Spending {
        self.mark_due(frame, asked);
        let units = match frame.budget.active {
            true => frame.budget.faces_per_frame.saturating_mul(FACE_COST),
            false => {
                self.job = None;
                0
            }
        };
        Spending {
            units,
            worked: Vec::new(),
            shown: false,
        }
    }

    fn mark_due(&mut self, frame: &Refresh, asked: &[usize]) {
        let offset = frame.scene.own_reflection_offset();
        self.frame += 1;
        for live in &mut self.live {
            let Some(probe) = frame.probes.get(live.index) else {
                continue;
            };
            let asked = (live.index.checked_sub(offset)).is_some_and(|l| asked.contains(&l));
            let shown = live.ready[live.shown];
            live.since = due(probe.refresh_mode, live.rendered, shown, asked)
                .then(|| live.since.unwrap_or(self.frame));
        }
    }

    pub fn end(&mut self, frame: &Refresh, array: &ProbeArray, spent: &Spending) {
        // A non-resident probe waits for no budget.
        let waits = |l: &&Live| {
            l.since.is_some()
                && l.fade.is_none()
                && !spent.worked.contains(&l.index)
                && array.holds(l)
        };
        let waiting = self.live.iter().filter(waits).count();
        let renders = frame.budget.active && frame.budget.faces_per_frame > 0;
        self.stats.waiting = waiting as u32;
        self.stats.pending = renders && (self.job.is_some() || waiting > 0);
        self.owed = renders && self.owes_a_cube(array, frame.probes);
    }
}

impl Refresh<'_> {
    pub(super) fn size_of(&self, index: usize) -> Option<u32> {
        let default = self.scene.lighting_settings.reflections.resolution;
        let probe = self.probes.get(index)?;
        Some(super::probe_size(probe, default))
    }
}

impl ProbeArray {
    pub(super) fn holds(&self, live: &Live) -> bool {
        let slot = |half: usize| self.slot(&live.key(half), live.size);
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
