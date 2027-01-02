//! What an editor at rest, which draws only after input, still has to draw.

use super::RealtimeProbes;
use crate::reflection_probes::ProbeArray;
use rusty_scene::{ReflectionProbe, RefreshMode};

impl RealtimeProbes {
    /// A one-shot render still due, or an every-frame probe not updated since the mark.
    pub(super) fn owes_a_cube(&self, array: &ProbeArray, probes: &[ReflectionProbe]) -> bool {
        self.live.iter().any(|live| {
            let owed = probes
                .get(live.index)
                .is_some_and(|p| match p.refresh_mode {
                    RefreshMode::EveryFrame => live.began <= self.mark,
                    _ => live.since.is_some(),
                });
            owed && array.holds(live)
        })
    }

    /// The editor saw activity: what an every-frame probe shows may be out of date.
    pub fn mark(&mut self) {
        self.mark = self.frame;
    }

    /// Whether the last refresh left a cube to draw, read once: a frame that refreshes none owes
    /// nothing.
    pub fn take_owed(&mut self) -> bool {
        std::mem::take(&mut self.owed)
    }
}
