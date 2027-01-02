//! What the probe array would take with no budget.

use std::borrow::Cow;
use std::collections::BTreeSet;

use super::ProbeArray;
use super::{gpu::cubes_bytes, SPARE_SLOTS};
use crate::realtime::RealtimeProbes;
use rusty_scene::ReflectionProbe;

impl ProbeArray {
    /// Every placed cube, near or far, at the largest one's face, as an array holds them; never
    /// less than `held`. The first call reads the header of each cube the budget kept out.
    pub fn wanted_bytes(
        &mut self,
        realtime: &mut RealtimeProbes,
        (probes, resolution): (Cow<[ReflectionProbe]>, u32),
        held: u64,
    ) -> u64 {
        let probes = realtime.stand_in(probes, resolution);
        let mut seen: BTreeSet<Cow<str>> = BTreeSet::new();
        let mut shapes = Vec::new();
        for path in probes.iter().map(|p| p.cubemap_path.as_str()) {
            if path.is_empty() || seen.contains(path) {
                continue;
            }
            if let Some(shape) = realtime.shape(path) {
                self.know(path, shape);
            }
            let Some(shape) = self.shape(path) else {
                continue;
            };
            seen.insert(Cow::Borrowed(path));
            shapes.push(shape);
            if let Some((back, shape)) = realtime.back_of(path) {
                seen.insert(Cow::Owned(back));
                shapes.push(shape);
            }
        }
        if shapes.is_empty() {
            return held;
        }
        let (face, mips) = self.target_size(&shapes);
        let cubes = shapes.len() + SPARE_SLOTS;
        let all = cubes_bytes(face, mips, cubes, self.format);
        all.max(held)
    }
}
