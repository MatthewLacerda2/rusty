use glam::{Mat4, Vec3};

use super::statics::Statics;
use super::{RenderObject, RenderScene, Seen, StaticRuns};
use crate::draw::batch::sort::{view_depth, TransparentOrder};
use crate::draw::batch::DrawItem;
use crate::draw::proxy_volume;
use crate::draw::visibility::{CameraCulls, ViewCull};
use crate::gpu::draw_buffers::{push_palette, JointMatrix};
use crate::lod::{packed_proxy, LodSelection};
use crate::motion::{track, MotionHistory};
use crate::{InstanceData, Renderer};
use rusty_scene::Scene;

/// A mesh's world bounds, `None` when they cannot be known (never culled).
type Bounds = Option<(Vec3, Vec3)>;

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

/// What a camera keeps: its static rows, and the objects drawn item by item, in
/// [`RenderScene::objects`] order.
struct Kept<'a> {
    rows: Seen,
    items: Vec<(u32, &'a RenderObject, Bounds)>,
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
            self.object_items(scene, at, (eye, outline), &mut history, &mut out);
        }
        retained.statics = statics;
        self.keep_scene(scene.id(), retained);
        (culls, visible)
    }

    fn see_slots(&mut self, object: &RenderObject, share: Option<f32>) {
        let Some(share) = share else {
            return;
        };
        for slot in &object.slots {
            self.streaming.see(slot.key.material, share);
        }
    }

    fn cull_scene<'a>(
        &self,
        scene: &Scene,
        (rs, statics): (&'a RenderScene, &Statics),
        (view, ringed, history): (&ViewCull, &[u32], Option<&MotionHistory>),
        culls: &mut CameraCulls,
    ) -> Kept<'a> {
        let object = |id: u32| Some((id, rs.objects.get(&id)?));
        let row_of = |o: u32| self.instancing.then(|| statics.row(o)).flatten();
        let pvs = view
            .occlusion
            .and_then(|eye| rs.occlusion.row(eye, view.mask));
        let hidden = |id| pvs.as_ref().is_some_and(|row| rs.occlusion.hides(row, id));
        // The rows this camera does not draw as they are kept.
        let mut aside = statics.none_seen();
        let mut lod_hidden = 0;
        for (_, o) in view.lod.hidden().filter_map(object) {
            lod_hidden += u32::from(self.camera_draws(o, view.mask));
            row_of(o.slot).into_iter().for_each(|row| aside.insert(row));
        }
        let mut listed: Vec<(u32, &RenderObject, bool)> = Vec::new();
        let ringed_or_volumes = ringed.iter().chain(&self.proxy_volumes.holders).copied();
        for (id, o) in ringed_or_volumes
            .chain(view.lod.levelled())
            .filter_map(object)
        {
            if let Some(row) = row_of(o.slot) {
                aside.insert(row);
                listed.push((id, o, false));
            }
        }
        let (mut rows, mut in_frustum) = (statics.none_seen(), 0);
        let mut keep = |row: u32| {
            let at = statics.at(row);
            if aside.contains(row as usize) || !rusty_scene::layer_in_mask(at.layer, view.mask) {
                return;
            }
            in_frustum += 1;
            if at.small(&view.small) {
                culls.size_culled += 1;
            } else if hidden(statics.id(row)) {
                culls.occluded += 1;
            } else {
                rows.insert(row);
            }
        };
        let mut others = Vec::new();
        let unsure = rs.camera_candidates(view.frustum, |id, slot| match row_of(slot) {
            Some(row) => keep(row),
            None => others.push(id),
        });
        listed.extend(
            others
                .into_iter()
                .filter_map(object)
                .map(|(id, o)| (id, o, true)),
        );
        match unsure {
            Some(unsure) => {
                for (id, o) in unsure.into_iter().filter_map(object) {
                    match row_of(o.slot) {
                        Some(row) => {
                            let (min, max) = statics.at(row).bounds;
                            if view.frustum.intersects_aabb(min, max) {
                                keep(row);
                            }
                        }
                        None => listed.push((id, o, false)),
                    }
                }
                listed.extend(rs.dynamic_objects().map(|(id, o)| (id, o, false)));
            }
            None => listed = rs.objects().map(|(id, o)| (id, o, false)).collect(),
        }
        listed.sort_unstable_by_key(|&(id, o, _)| (o.seq, id));
        listed.dedup_by_key(|&mut (id, _, _)| id);
        let mut items = Vec::new();
        for (id, object, inside) in listed {
            if !self.camera_draws(object, view.mask) || view.lod.hides(id) {
                continue;
            }
            let bounds = self.object_bounds(scene, id, object);
            let outside = |(min, max): (Vec3, Vec3)| !view.frustum.intersects_aabb(min, max);
            if !inside && bounds.is_some_and(outside) {
                continue;
            }
            in_frustum += 1;
            let small = |(min, max): (Vec3, Vec3)| {
                let centre = (min + max) * 0.5;
                view.small
                    .culls_by(object.small, centre, object.local_aabb, object.world)
            };
            if bounds.is_some_and(small) {
                culls.size_culled += 1;
                continue;
            }
            if hidden(id) && !ringed.contains(&id) {
                culls.occluded += 1;
                continue;
            }
            if object.resident && !object.slots.is_empty() {
                items.push((id, object, bounds));
            }
        }
        let moved = history
            .map(|h| statics.take_moved(&mut rows, h))
            .unwrap_or_default();
        if !moved.is_empty() {
            let moved = moved.into_iter().filter_map(|row| object(statics.id(row)));
            items.extend(moved.map(|(id, o)| (id, o, o.bounds)));
            items.sort_unstable_by_key(|&(id, o, _)| (o.seq, id));
        }
        let tested = rs.shown_in(view.mask, !self.capture.static_only) - lod_hidden;
        debug_assert!(in_frustum <= tested, "{in_frustum} kept of {tested} tested");
        culls.lod_hidden += lod_hidden;
        culls.tested += tested;
        culls.culled += tested.saturating_sub(in_frustum);
        Kept { rows, items }
    }

    /// Whether a camera of culling `mask` draws the object at all, before LOD and its bounds.
    fn camera_draws(&self, object: &RenderObject, mask: u32) -> bool {
        let static_only = self.capture.static_only && !object.is_static;
        object.shown && !static_only && rusty_scene::layer_in_mask(object.layer, mask)
    }

    fn object_bounds(&self, scene: &Scene, id: u32, object: &RenderObject) -> Bounds {
        if !object.palette {
            return object.bounds;
        }
        let mesh = scene.world.mesh(id)?;
        self.gpu_mesh_of(object.mesh)?
            .world_bounds(&mesh, object.world)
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
        let depth = view_depth(centre, eye.0, eye.1);
        for slot in &object.slots {
            let item = DrawItem {
                key: crate::draw::batch::BatchKey {
                    bone_base,
                    ..slot.key
                },
                instance,
                depth,
                outline,
            };
            match slot.transparent {
                true => out.transparent.push((item, slot.order(depth))),
                false => out.opaque.push(item),
            }
        }
    }
}

#[cfg(test)]
#[path = "draw_tests.rs"]
pub(super) mod tests;
