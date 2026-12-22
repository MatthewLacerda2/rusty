//! One realtime probe's two cubes: which shows, whether it is due, and the fade between them.

use super::{RealtimeProbes, KEY};
use crate::ibl::cubemap::CubeShape;
use crate::ibl::reflection_prefilter::mip_count;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Live {
    pub index: usize,
    /// The probe's own, which its cubes and update follow as indices shift.
    pub id: u64,
    /// The refresh its last finished update began on.
    pub began: u64,
    /// Texels.
    pub size: u32,
    pub shown: usize,
    pub ready: [bool; 2],
    /// Since it woke.
    pub rendered: bool,
    /// Holds a back slot; else updates overwrite the shown cube.
    pub paired: bool,
    /// The frame it became due.
    pub since: Option<u64>,
    pub fade: Option<Fade>,
}

/// From the back cube to the shown one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Fade {
    pub elapsed: f32,
    pub length: f32,
}

impl Live {
    pub fn key(&self, half: usize) -> String {
        format!("{KEY}{}/{half}/{}", self.id, self.size)
    }

    pub fn shape(&self) -> CubeShape {
        CubeShape {
            size: self.size,
            mips: mip_count(self.size),
        }
    }
}

impl RealtimeProbes {
    pub(crate) fn pair(&mut self, key: &str, paired: bool) {
        if let Some((i, _)) = self.position(key) {
            self.live[i].paired = paired;
            if !paired {
                self.live[i].fade = None;
            }
        }
    }

    /// The cube `key` fades from, and its weight.
    pub(crate) fn fading(&self, key: &str) -> Option<(String, f32)> {
        let (live, half) = self.half(key)?;
        let fade = live.fade.filter(|_| half == live.shown)?;
        let old = 1.0 - fade.elapsed / fade.length;
        Some((live.key(1 - live.shown), old))
    }

    /// Outside Play the clock stands still, so no fade is kept.
    pub(super) fn advance(&mut self, time: f32, playing: bool) {
        let dt = self.time.replace(time).map_or(0.0, |t| (time - t).max(0.0));
        for live in &mut self.live {
            live.fade = live.fade.filter(|_| playing).and_then(|mut f| {
                f.elapsed += dt;
                (f.elapsed < f.length).then_some(f)
            });
        }
    }

    /// A finished cube fades in only over one that showed. `again`: it still owes a wake's render.
    pub(super) fn show(
        &mut self,
        index: usize,
        (back, began, again): (bool, u64, bool),
        fade: f32,
    ) {
        if let Some(live) = self.live.iter_mut().find(|l| l.index == index) {
            let had = live.ready[live.shown];
            if back {
                live.shown = 1 - live.shown;
            }
            live.ready[live.shown] = true;
            (live.rendered, live.since, live.began) = (!again, None, began);
            live.fade = (back && had && fade > 0.0).then_some(Fade {
                elapsed: 0.0,
                length: fade,
            });
        }
    }
}
