use super::super::alloc::cells;
use super::super::plan::{casting, faces, Candidate, MIN_TILE};
use super::super::view::Frame;
use super::super::{CaptureTiles, ShadowSlots};

/// In cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Want {
    /// For every lamp in reach that casts now, in view or not, and every other a realtime probe
    /// shows.
    pub now: u64,
    /// With what the lamps that are dark or just out of reach still hold.
    pub kept: u64,
}

impl Want {
    /// `slots` are the frame's scene's, or none.
    pub(crate) fn of(frame: &Frame, slots: Option<&ShadowSlots>, probe: &CaptureTiles) -> Self {
        let mut asking = Vec::new();
        let mut now = 0;
        for Candidate { light, size, .. } in casting(frame, |_| true) {
            let (id, faces) = (frame.ids[light], faces(&frame.lights[light].0));
            let settled = slots.and_then(|slots| slots.settled(id, faces));
            now += u64::from(faces * cells(settled.map_or(size, |settled| settled.max(size))));
            asking.push(id);
        }
        asking.sort_unstable();
        let asks = |id: u32| asking.binary_search(&id).is_ok();
        let probes = probe
            .asked()
            .filter(|&(id, _)| !asks(id) && frame.ids.contains(&id));
        now += probes
            .map(|(_, faces)| u64::from(faces * cells(MIN_TILE)))
            .sum::<u64>();
        let held = slots.into_iter().flat_map(ShadowSlots::held);
        let idle = held.filter(|&(id, _)| !asks(id));
        Self {
            now,
            kept: now + idle.map(|(_, cells)| u64::from(cells)).sum::<u64>(),
        }
    }
}
