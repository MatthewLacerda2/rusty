//! Realtime reflection probes, captured and prefiltered on the GPU into two slots each of the
//! probe array (shown and back), with no readback. Nothing is allocated without one.

mod capture;
mod passes;
mod refresh;
mod scratch;
mod write;

use std::borrow::Cow;

use self::scratch::Scratch;
use super::cubemap::CubeShape;
use super::reflection_prefilter::mip_count;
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
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Live {
    index: usize,
    /// Texels.
    size: u32,
    shown: usize,
    ready: [bool; 2],
    /// Since it woke: a probe turned realtime, or its scene loaded, Played or Stopped.
    rendered: bool,
}

impl Live {
    fn key(&self, half: usize) -> String {
        format!("{KEY}{}/{half}/{}", self.index, self.size)
    }

    fn shape(&self) -> CubeShape {
        CubeShape {
            size: self.size,
            mips: mip_count(self.size),
        }
    }
}

fn probe_size(probe: &ReflectionProbe, default: u32) -> u32 {
    clamp_resolution(probe.resolution.unwrap_or(default))
}

pub(crate) fn is_key(path: &str) -> bool {
    path.starts_with(KEY)
}

impl RealtimeProbes {
    /// Indices into `Renderer::bindable_probes`.
    pub(crate) fn set(&mut self, indices: &[usize]) {
        let kept = |i: &usize| self.live.iter().find(|l| l.index == *i).copied();
        let fresh = |&index| Live {
            index,
            size: 0,
            shown: 0,
            ready: [false; 2],
            rendered: false,
        };
        self.live = indices
            .iter()
            .map(|i| kept(i).unwrap_or(fresh(i)))
            .collect();
        if self.live.is_empty() {
            self.scratch = None;
        }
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
                (live.size, live.ready) = (size, [false; 2]);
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
        let live = self.live.iter().find(|l| l.key(l.shown) == key)?;
        Some((live.key(1 - live.shown), live.shape()))
    }

    pub(crate) fn shape(&self, key: &str) -> Option<CubeShape> {
        self.half(key).map(|(live, _)| live.shape())
    }

    pub(crate) fn ready(&self, key: &str) -> bool {
        self.half(key).is_some_and(|(live, half)| live.ready[half])
    }

    pub(crate) fn lost(&mut self, key: &str) {
        if let Some(at) = self.position(key) {
            let (i, half) = at;
            self.live[i].ready[half] = false;
        }
    }

    fn half(&self, key: &str) -> Option<(&Live, usize)> {
        self.position(key).map(|(i, half)| (&self.live[i], half))
    }

    fn position(&self, key: &str) -> Option<(usize, usize)> {
        (self.live.iter().enumerate())
            .flat_map(|(i, l)| [(i, 0), (i, 1)].map(|(i, h)| (i, h, l.key(h))))
            .find(|(.., k)| k == key)
            .map(|(i, half, _)| (i, half))
    }

    fn live(&self, index: usize) -> Option<&Live> {
        self.live.iter().find(|l| l.index == index)
    }

    fn show_back(&mut self, index: usize) {
        if let Some(live) = self.live.iter_mut().find(|l| l.index == index) {
            live.shown = 1 - live.shown;
            live.ready[live.shown] = true;
            live.rendered = true;
        }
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
#[path = "room_tests.rs"]
mod room_tests;

#[cfg(test)]
#[path = "capture_tests.rs"]
mod capture_tests;

#[cfg(test)]
#[path = "face_tests.rs"]
mod face_tests;

#[cfg(test)]
#[path = "mode_tests.rs"]
mod mode_tests;

#[cfg(test)]
#[path = "baked_tests.rs"]
mod baked_tests;
