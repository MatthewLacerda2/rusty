use std::borrow::Cow;

use glam::Vec3;

use crate::ibl::reflection_probes::Placement;
use crate::{RenderSwitch, Renderer};
use rusty_scene::{ReflectionProbe, Scene};

impl Renderer {
    /// A bake capture reflects the sky alone, as Unity's one reflection bounce does: a cube
    /// it read would be the last bake's, so every bake would differ from the one before.
    /// Every loaded scene's probes (`Scene::reflection_candidates`), copies moved by a shift.
    pub(crate) fn bindable_probes<'a>(&self, scene: &'a Scene) -> Cow<'a, [ReflectionProbe]> {
        let on = self.switches.on(RenderSwitch::ReflectionProbes);
        if self.capture.static_only || !on {
            return Cow::Borrowed(&[]);
        }
        let listed = scene.reflection_candidates();
        let origin = &scene.loaded.origin;
        if origin.is_zero() {
            return listed;
        }
        let by = -origin.offset_f32();
        let moved = |p: &ReflectionProbe| ReflectionProbe {
            position: p.position + by,
            box_min: p.box_min + by,
            box_max: p.box_max + by,
            ..p.clone()
        };
        Cow::Owned(listed.iter().map(moved).collect())
    }

    pub(crate) fn update_reflection_probes(&mut self, scene: &Scene, camera_pos: Vec3) {
        let settings = &scene.lighting_settings.reflections;
        let at = Placement {
            probes: self.bindable_probes(scene),
            resolution: settings.resolution,
            budget: settings.budget_bytes(),
            eye: camera_pos,
        };
        let gpu = ibl_gpu!(self);
        self.global_bind_group_dirty |=
            (self.reflection_probes).update(gpu, &mut self.realtime_probes, at);
    }

    /// What the probe array would take with no budget.
    pub(crate) fn wanted_reflections(&mut self, scene: &Scene, held: u64) -> u64 {
        let resolution = scene.lighting_settings.reflections.resolution;
        let probes = (self.bindable_probes(scene), resolution);
        (self.reflection_probes).wanted_bytes(&mut self.realtime_probes, probes, held)
    }
}
