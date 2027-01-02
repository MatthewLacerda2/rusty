mod still;

use glam::{Mat4, Vec3};

pub(crate) use still::settle_debris;

use super::{RenderObject, SlotDraw, SlotTable, StaticRuns};
use crate::draw::batch::sort::{view_depth, TransparentOrder};
use crate::draw::batch::{DrawItem, IndexRun};
use crate::draw::proxy_volume;
use crate::draw::visibility::{CameraCulls, ViewCull};
use crate::gpu::draw_buffers::{push_palette, JointMatrix};
use crate::lod::mesh_levels::{gloss, LevelPick};
use crate::lod::{max_scale, packed_motion, packed_proxy, LodSelection, STILL};
use crate::motion::{track, MotionHistory};
use crate::{InstanceData, MaterialData, Renderer};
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
    pub picks: &'a mut LevelPick,
}

fn hiz_testable(object: &RenderObject, outline: bool) -> bool {
    !outline && !object.moving
}

fn pick_level(
    (id, object, bounds): (u32, &RenderObject, Bounds),
    (palette, records): (&[Mat4], &SlotTable<MaterialData>),
    picks: &mut LevelPick,
) -> usize {
    let Some(levels) = &object.levels else {
        return 0;
    };
    // A rig authored in centimetres carries its unit in the pose.
    let posed = palette.iter().copied().map(max_scale).reduce(f32::max);
    let scale = max_scale(object.world) * posed.unwrap_or(1.0);
    let gloss = gloss(object.slots.iter().map(|s| records.get(s.key.record)));
    picks.of((id, object.slot), levels, (bounds, (scale, gloss)))
}

/// What `level` draws of `slot`, if anything.
fn run_at(
    object: &RenderObject,
    level: usize,
    (slot, picks): (&SlotDraw, &mut LevelPick),
) -> Option<IndexRun> {
    let full = slot.key.indices;
    let levels = object.levels.as_ref();
    let run = levels.map_or(full, |levels| levels.run(level, full));
    picks.note(full, run);
    (run.len() > 0).then_some(run)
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
        let last = history.as_deref();
        let kept = self.cull_scene(
            scene,
            (&retained, &statics),
            (view, ringed, last),
            &mut culls,
        );
        self.lap("solids.cull");
        let tested = out.tested.as_deref_mut();
        let probes = &self.reflection_probes;
        let (runs, mut visible) = statics.runs(
            &kept.rows,
            (eye, view.near.as_ref()),
            (probes, self.retained.records.table()),
            (tested, out.picks),
        );
        for run in runs.runs.iter().filter(|_| view.near.is_some()) {
            self.see(&run.key, &run.worn);
        }
        *out.statics = runs;
        if let Some(history) = history.as_deref_mut() {
            statics.record(kept.rows, history);
        }
        for &(id, object, bounds) in &kept.items {
            visible += 1;
            if let Some(near) = &view.near {
                self.see_object(scene, (id, object, bounds), near);
            }
            let outline = ringed.contains(&id);
            let testable = bounds.filter(|_| hiz_testable(object, outline));
            if let (Some(tested), Some(bounds)) = (out.tested.as_mut(), testable) {
                tested.push((object.slot, bounds));
            }
            let at = (id, object, bounds);
            self.object_items(scene, at, (eye, outline), &mut history, &mut out);
        }
        visible += self.ghost_solids(scene, (view, eye), &mut out);
        if let Some(history) = history {
            self.settle_shown(scene, (&retained, &kept.items), history, out.transparent);
        }
        retained.statics = statics;
        culls.levels = out.picks.saved();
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
            self.object_items(scene, at, (eye, false), &mut None, out);
        }
        self.stand_ins.keep_ghosts(scene.id(), ghosts);
        drawn
    }

    fn object_items(
        &mut self,
        scene: &Scene,
        (id, object, bounds): (u32, &RenderObject, Bounds),
        (eye, outline): ((Vec3, Vec3), bool),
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
        let worn = (palette, self.retained.records.table());
        let level = pick_level((id, object, bounds), worn, out.picks);
        let dusts = self.particle_renderer.gpu.dusts((scene.id(), id));
        for (at, slot) in (0..).zip(&object.slots) {
            let Some(indices) = run_at(object, level, (slot, &mut *out.picks)) else {
                continue;
            };
            let mut item = DrawItem {
                key: crate::draw::batch::BatchKey {
                    bone_base,
                    indices,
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
