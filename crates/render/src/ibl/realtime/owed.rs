//! What an editor at rest, which draws only after input, still has to draw.

use crate::Renderer;
use rusty_scene::{ReflectionProbe, RefreshMode};

impl Renderer {
    /// A one-shot render still due, or an every-frame probe not updated since the mark.
    pub(super) fn owes_a_cube(&self, probes: &[ReflectionProbe]) -> bool {
        let mark = self.realtime_probes.mark;
        self.realtime_probes.live.iter().any(|live| {
            let owed = probes
                .get(live.index)
                .is_some_and(|p| match p.refresh_mode {
                    RefreshMode::EveryFrame => live.began <= mark,
                    _ => live.since.is_some(),
                });
            owed && self.holds_slot(live)
        })
    }

    /// The editor saw activity: what an every-frame probe shows may be out of date.
    pub fn mark_realtime_probes(&mut self) {
        self.realtime_probes.mark = self.realtime_probes.frame;
    }

    /// Whether the last refresh left a realtime probe's cube to draw, read once: a frame that
    /// refreshes none owes nothing.
    pub fn take_realtime_probes_owed(&mut self) -> bool {
        std::mem::take(&mut self.realtime_probes.owed)
    }
}
