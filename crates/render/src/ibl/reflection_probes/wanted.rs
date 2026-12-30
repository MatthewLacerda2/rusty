//! What the probe array would take with no budget.

use std::borrow::Cow;
use std::collections::BTreeSet;

use super::{gpu::cubes_bytes, SPARE_SLOTS};
use crate::Renderer;
use rusty_scene::Scene;

impl Renderer {
    /// Every placed cube, near or far, at the largest one's face, as an array holds them; never
    /// less than `held`. The first call reads the header of each cube the budget kept out.
    pub(crate) fn wanted_reflections(&mut self, scene: &Scene, held: u64) -> u64 {
        let default = scene.lighting_settings.reflections.resolution;
        let probes = self.bindable_probes(scene);
        let probes = self.realtime_probes.stand_in(probes, default);
        let mut seen: BTreeSet<Cow<str>> = BTreeSet::new();
        let mut shapes = Vec::new();
        for path in probes.iter().map(|p| p.cubemap_path.as_str()) {
            if path.is_empty() || seen.contains(path) {
                continue;
            }
            if let Some(shape) = self.realtime_probes.shape(path) {
                self.reflection_probes.know(path, shape);
            }
            let Some(shape) = self.reflection_probes.shape(path) else {
                continue;
            };
            seen.insert(Cow::Borrowed(path));
            shapes.push(shape);
            if let Some((back, shape)) = self.realtime_probes.back_of(path) {
                seen.insert(Cow::Owned(back));
                shapes.push(shape);
            }
        }
        if shapes.is_empty() {
            return held;
        }
        let (face, mips) = self.reflection_probes.target_size(&shapes);
        let cubes = shapes.len() + SPARE_SLOTS;
        let all = cubes_bytes(face, mips, cubes, self.reflection_probes.format());
        all.max(held)
    }
}
