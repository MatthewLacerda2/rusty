//! Realtime reflection probes, captured and prefiltered on the GPU into two slots each of the
//! probe array.

mod capture;
mod live;
mod owed;
mod passes;
mod refresh;
mod scratch;
mod slicing;
mod write;

use std::borrow::Cow;

use self::live::Live;
use self::scratch::Scratch;
use self::slicing::Job;
use super::cubemap::CubeShape;
use rusty_scene::lighting::reflection_probe::clamp_resolution;
use rusty_scene::ReflectionProbe;

/// No file path holds a NUL.
const KEY: &str = "\0realtime/";

#[derive(Default)]
pub(crate) struct RealtimeProbes {
    live: Vec<Live>,
    scratch: Option<Scratch>,
    /// What the probes last woke under: a change renders every `OnAwake` probe again.
    woke: Option<refresh::Wake>,
    job: Option<Job>,
    /// Refreshes so far.
    frame: u64,
    /// `frame` at the editor's last activity.
    mark: u64,
    owed: bool,
    /// The last UI clock.
    time: Option<f32>,
    pub(crate) stats: ProbeFrameStats,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct ProbeFrameStats {
    pub faces: u32,
    /// Shadow atlas tiles whose static casters those faces drew.
    pub tiles_baked: u32,
    /// Due, and given no budget.
    pub waiting: u32,
    /// Another draw advances an update.
    pub pending: bool,
}

fn probe_size(probe: &ReflectionProbe, default: u32) -> u32 {
    clamp_resolution(probe.resolution.unwrap_or(default))
}

pub(crate) fn is_key(path: &str) -> bool {
    path.starts_with(KEY)
}

impl RealtimeProbes {
    /// `(index in `bindable_probes`, id)`.
    pub(crate) fn set(&mut self, probes: &[(usize, u64)]) {
        let kept = |id| self.live.iter().find(|l| l.id == id).copied();
        let fresh = |index, id| Live {
            index,
            id,
            began: 0,
            size: 0,
            shown: 0,
            ready: [false; 2],
            rendered: false,
            paired: true,
            since: None,
            fade: None,
        };
        self.live = (probes.iter())
            .map(|&(index, id)| match kept(id) {
                Some(live) => Live { index, ..live },
                None => fresh(index, id),
            })
            .collect();
        if self.live.is_empty() {
            self.scratch = None;
        }
        self.job = self.job.take().and_then(|mut job| {
            let id = job.probe.id.get();
            job.index = self.live.iter().find(|l| l.id == id)?.index;
            Some(job)
        });
    }

    /// A realtime probe's path becomes its shown cube's key.
    pub(crate) fn stand_in<'a>(
        &mut self,
        probes: Cow<'a, [ReflectionProbe]>,
        default: u32,
    ) -> Cow<'a, [ReflectionProbe]> {
        if self.live.is_empty() {
            return probes;
        }
        let mut probes = probes.into_owned();
        for live in &mut self.live {
            let Some(probe) = probes.get_mut(live.index) else {
                continue;
            };
            let size = probe_size(probe, default);
            if size != live.size {
                (live.size, live.ready, live.fade) = (size, [false; 2], None);
            }
            probe.cubemap_path = live.key(live.shown);
            // Never normalised by the baked light: it shows light the bake never saw.
            probe.irradiance = None;
        }
        Cow::Owned(probes)
    }

    /// As placement keyed it.
    pub(crate) fn placed<'a>(
        &self,
        index: usize,
        probe: &'a ReflectionProbe,
    ) -> Cow<'a, ReflectionProbe> {
        let Some(live) = self.live(index) else {
            return Cow::Borrowed(probe);
        };
        Cow::Owned(ReflectionProbe {
            cubemap_path: live.key(live.shown),
            irradiance: None,
            ..probe.clone()
        })
    }

    pub(crate) fn back_of(&self, key: &str) -> Option<(String, CubeShape)> {
        let (live, _) = self.half(key).filter(|&(l, half)| half == l.shown)?;
        Some((live.key(1 - live.shown), live.shape()))
    }

    pub(crate) fn shape(&self, key: &str) -> Option<CubeShape> {
        self.half(key).map(|(live, _)| live.shape())
    }

    pub(crate) fn ready(&self, key: &str) -> bool {
        self.half(key).is_some_and(|(live, half)| live.ready[half])
    }

    pub(crate) fn lost(&mut self, key: &str) {
        if let Some((i, half)) = self.position(key) {
            (self.live[i].ready[half], self.live[i].fade) = (false, None);
        }
    }

    fn half(&self, key: &str) -> Option<(&Live, usize)> {
        self.position(key).map(|(i, half)| (&self.live[i], half))
    }

    fn position(&self, key: &str) -> Option<(usize, usize)> {
        let mut parts = key.strip_prefix(KEY)?.split('/');
        let id: u64 = parts.next()?.parse().ok()?;
        let half: usize = parts.next()?.parse().ok()?;
        let size: u32 = parts.next()?.parse().ok()?;
        let at = (self.live.iter()).position(|l| l.id == id && l.size == size)?;
        Some((at, half))
    }

    fn live(&self, index: usize) -> Option<&Live> {
        self.live.iter().find(|l| l.index == index)
    }

    /// Shown first.
    #[cfg(test)]
    fn keys(&self, index: usize) -> [String; 2] {
        let live = self.live(index).expect("a realtime probe");
        [live.key(live.shown), live.key(1 - live.shown)]
    }

    pub(crate) fn gpu_bytes(&self) -> u64 {
        self.scratch.as_ref().map_or(0, Scratch::gpu_bytes)
    }
}

#[cfg(test)]
#[path = "residency_tests.rs"]
mod residency_tests;

#[cfg(test)]
#[path = "pairs_tests.rs"]
mod pairs_tests;

#[cfg(test)]
#[path = "room_tests.rs"]
mod room_tests;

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
#[path = "mode_tests.rs"]
mod mode_tests;

#[cfg(test)]
#[path = "asked_tests.rs"]
mod asked_tests;

#[cfg(test)]
#[path = "baked_tests.rs"]
mod baked_tests;

#[cfg(test)]
#[path = "slice_tests.rs"]
mod slice_tests;

#[cfg(test)]
#[path = "fade_tests.rs"]
mod fade_tests;

#[cfg(test)]
#[path = "held_tests.rs"]
mod held_tests;

#[cfg(test)]
#[path = "budget_tests.rs"]
mod budget_tests;

#[cfg(test)]
#[path = "shift_tests.rs"]
mod shift_tests;

#[cfg(test)]
#[path = "rebuilt_tests.rs"]
mod rebuilt_tests;

#[cfg(test)]
#[path = "owed_tests.rs"]
mod owed_tests;

#[cfg(test)]
#[path = "shadow_tests.rs"]
mod shadow_tests;

#[cfg(test)]
#[path = "own_shadow_tests.rs"]
mod own_shadow_tests;

#[cfg(test)]
mod kept_shadow_tests;
