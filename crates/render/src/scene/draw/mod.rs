mod still;

use glam::{Mat4, Vec3};

pub(crate) use still::settle_debris;

use super::{RenderObject, StaticRuns};
use crate::draw::batch::sort::{view_depth, TransparentOrder};
use crate::draw::batch::DrawItem;
use crate::draw::proxy_volume;
use crate::draw::visibility::{CameraCulls, ViewCull};
use crate::gpu::draw_buffers::{push_palette, JointMatrix};
use crate::lod::{packed_motion, packed_proxy, LodSelection, STILL};
use crate::motion::{track, MotionHistory};
use crate::{InstanceData, Renderer};
use rusty_scene::Scene;

/// A mesh's world bounds, `None` when they cannot be known (never culled).
pub(super) type Bounds = Option<(Vec3, Vec3)>;

pub(crate) struct CameraSolids<'a> {
    pub opaque: &'a mut Vec<DrawItem>,
    pub transparent: &'a mut Vec<(DrawItem, TransparentOrder)>,
    pub statics: &'a mut StaticRuns,
    pub joints: &'a mut Vec<JointMatrix>,
    pub proxies: &'a mut proxy_volume::Frame,
    /// The camera's LOD selection, for `LodLevel`.
    pub lod: &'a LodSelection,
    pub tested: Option<&'a mut Vec<(u32, (Vec3, Vec3))>>,
}

fn hiz_testable(object: &RenderObject, outline: bool) -> bool {
    !outline && !object.moving
}

impl Renderer {
    pub(crate) fn camera_solids(
        &mut self,
        scene: &Scene,
        (view, eye, ringed): (&ViewCull, (Vec3, Vec3), &[u32]),
        mut out: CameraSolids,
        mut history: Option<&mut MotionHistory>,
    ) -> (CameraCulls, u32) {
        if self.retained.scene(scene.id()).is_none() {
            self.extract_scene(scene);
        }
        let mut retained = self.retained.take(scene.id());
        let mut statics = std::mem::take(&mut retained.statics);
        let mut culls = CameraCulls::default();
        let streams = self.streams_textures();
        let last = history.as_deref();
        let kept = self.cull_scene(
            scene,
            (&retained, &statics),
            (view, ringed, last),
            &mut culls,
        );
        self.lap("solids.cull");
        let dusting = self.particle_renderer.gpu.dusting(scene.id());
        let tested = out.tested.as_deref_mut();
        let probes = &self.reflection_probes;
        let (runs, mut visible) = statics.runs(&kept.rows, (eye, &view.small), probes, tested);
        for run in runs.runs.iter().filter(|_| streams) {
            self.streaming.see(run.key.material, run.share);
        }
        *out.statics = runs;
        if let Some(history) = history.as_deref_mut() {
            statics.record(kept.rows, history);
        }
        for &(id, object, bounds) in &kept.items {
            visible += 1;
            if let Some((min, max)) = bounds.filter(|_| streams) {
                self.see_slots(
                    object,
                    view.small
                        .share((min + max) * 0.5, (max - min).max_element()),
                );
            }
            let outline = ringed.contains(&id);
            let testable = bounds.filter(|_| hiz_testable(object, outline));
            if let (Some(tested), Some(bounds)) = (out.tested.as_mut(), testable) {
                tested.push((object.slot, bounds));
            }
            let at = (id, object, bounds);
            let again = (outline, dusting.contains(&id));
            self.object_items(scene, at, (eye, again), &mut history, &mut out);
        }
        visible += self.ghost_solids(scene, (view, eye), &mut out);
        if let Some(history) = history {
            self.settle_shown(scene, (&retained, &kept.items), history, out.transparent);
        }
        retained.statics = statics;
        self.keep_scene(scene.id(), retained);
        (culls, visible)
    }

    /// The objects of a piece that just left, fading out: still, and only for a camera whose
    /// selection fades them.
    fn ghost_solids(
        &mut self,
        scene: &Scene,
        (view, eye): (&ViewCull, (Vec3, Vec3)),
        out: &mut CameraSolids,
    ) -> u32 {
        let ghosts = self.stand_ins.take_ghosts(scene.id());
        let mut drawn = 0;
        for (id, object) in ghosts.iter().flatten() {
            let outside = |(min, max): (Vec3, Vec3)| !view.frustum.intersects_aabb(min, max);
            let unseen =
                !self.camera_draws(object, view.mask) || object.bounds.is_some_and(outside);
            if out.lod.fade(*id) == 0 || out.lod.hides(*id) || unseen || !object.resident {
                continue;
            }
            drawn += 1;
            let at = (*id, object, object.bounds);
            self.object_items(scene, at, (eye, (false, false)), &mut None, out);
        }
        self.stand_ins.keep_ghosts(scene.id(), ghosts);
        drawn
    }

    fn see_slots(&mut self, object: &RenderObject, share: Option<f32>) {
        let Some(share) = share else {
            return;
        };
        for slot in &object.slots {
            self.streaming.see(slot.key.material, share);
        }
    }

    fn object_items(
        &mut self,
        scene: &Scene,
        (id, object, bounds): (u32, &RenderObject, Bounds),
        (eye, (outline, dusts)): ((Vec3, Vec3), (bool, bool)),
        history: &mut Option<&mut MotionHistory>,
        out: &mut CameraSolids,
    ) {
        let mesh = object.palette.then(|| scene.world.mesh(id)).flatten();
        let palette: &[Mat4] = mesh.as_ref().map_or(&[], |m| m.active_palette());
        let centre = object.centre(bounds);
        let mut instance = InstanceData::of(object.slot);
        instance.reflection_probe = self.reflection_probes.probe_for(centre);
        let use_sh = self.retained.objects.get(object.slot).use_sh == 1;
        let mut volume = 0;
        // A capture bakes the probes a proxy volume samples, so it binds none.
        if use_sh && !self.capture.static_only {
            let at = (object.world, object.local_aabb);
            volume = self.proxy_volumes.push(scene, id, at, out.proxies);
        }
        instance.proxy_volume = packed_proxy(volume, out.lod.level(id));
        let bone_base = push_palette(out.joints, palette);
        if let Some(history) = history.as_deref_mut().filter(|_| object.writes_velocity()) {
            let pose = (object.world, palette);
            track(history, id, pose, out.joints, &mut instance);
        }
        let fade = out.lod.fade(id);
        instance.motion = packed_motion(instance.motion, fade);
        let still = self.keeps_look(scene, (id, object, palette), history.as_deref_mut());
        let depth = view_depth(centre, eye.0, eye.1);
        for (at, slot) in (0..).zip(&object.slots) {
            let mut item = DrawItem {
                key: crate::draw::batch::BatchKey {
                    bone_base,
                    // A depth-only pipeline has no fragment stage to drop the pixels in.
                    depth_only: slot.key.depth_only && fade == 0,
                    ..slot.key
                },
                instance,
                depth,
                outline,
                dust: dusts.then_some((id, at)),
            };
            if still && slot.settles {
                item.instance.proxy_volume |= STILL;
            }
            match slot.transparent {
                true => out.transparent.push((item, slot.order(depth))),
                false => out.opaque.push(item),
            }
        }
    }
}
