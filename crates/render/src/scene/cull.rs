use glam::Vec3;

use super::casters::Brief;
use super::draw::Bounds;
use super::statics::Statics;
use super::{RenderObject, RenderScene, Rows, Seen};
use crate::draw::visibility::{CameraCulls, ViewCull};
use crate::motion::MotionHistory;
use crate::Renderer;
use rusty_scene::Scene;

/// What a camera keeps: its static rows, and the objects drawn item by item, in
/// [`RenderScene::objects`] order.
pub(super) struct Kept<'a> {
    pub rows: Seen,
    pub items: Vec<(u32, &'a RenderObject, Bounds)>,
}

/// An object to test on its own, and whether the tree already found it in the frustum.
type Listed<'a> = (u32, &'a RenderObject, bool);

struct Cull<'a, 'v> {
    renderer: &'v Renderer,
    scene: &'v Scene,
    rs: &'a RenderScene,
    statics: &'v Statics,
    view: &'v ViewCull<'v>,
    ringed: &'v [u32],
    pvs: Option<Rows>,
}

#[derive(Default)]
struct Tally {
    in_frustum: u32,
    small: u32,
    occluded: u32,
}

impl Renderer {
    pub(super) fn cull_scene<'a>(
        &self,
        scene: &Scene,
        (rs, statics): (&'a RenderScene, &Statics),
        (view, ringed, history): (&ViewCull, &[u32], Option<&MotionHistory>),
        culls: &mut CameraCulls,
    ) -> Kept<'a> {
        let pvs = view
            .occlusion
            .and_then(|eye| rs.occlusion.row(eye, view.mask));
        let cull = Cull {
            renderer: self,
            scene,
            rs,
            statics,
            view,
            ringed,
            pvs,
        };
        let mut tally = Tally::default();
        let (aside, lod_hidden, mut listed) = cull.aside();
        let mut rows = cull.rows(&aside, &mut listed, &mut tally);
        let mut items = cull.items(listed, &mut tally);
        let moved = history.map_or_else(Vec::new, |h| statics.take_moved(&mut rows, h));
        if !moved.is_empty() {
            let moved = moved
                .into_iter()
                .filter_map(|row| cull.object(statics.id(row)));
            items.extend(moved.map(|(id, o)| (id, o, o.bounds)));
            items.sort_unstable_by_key(|&(id, o, _)| (o.seq, id));
        }
        let tested = rs.shown_in(view.mask, !self.capture.static_only) - lod_hidden;
        let in_frustum = tally.in_frustum;
        debug_assert!(in_frustum <= tested, "{in_frustum} kept of {tested} tested");
        culls.lod_hidden += lod_hidden;
        culls.tested += tested;
        culls.culled += tested.saturating_sub(in_frustum);
        culls.size_culled += tally.small;
        culls.occluded += tally.occluded;
        Kept { rows, items }
    }

    /// Whether a camera of culling `mask` draws the object at all, before LOD and its bounds.
    pub(crate) fn camera_draws(&self, object: &RenderObject, mask: u32) -> bool {
        self.camera_draws_brief(Brief::of(object), mask)
    }

    fn camera_draws_brief(&self, object: Brief, mask: u32) -> bool {
        let static_only = self.capture.static_only && !object.is_static;
        object.shown && !static_only && rusty_scene::layer_in_mask(object.layer, mask)
    }

    pub(crate) fn object_bounds(&self, scene: &Scene, id: u32, object: &RenderObject) -> Bounds {
        if !object.palette {
            return object.bounds;
        }
        let mesh = scene.world.mesh(id)?;
        self.gpu_mesh_of(object.mesh)?
            .world_bounds(&mesh, object.world)
    }
}

impl<'a> Cull<'a, '_> {
    fn object(&self, id: u32) -> Option<(u32, &'a RenderObject)> {
        Some((id, self.rs.objects.get(&id)?))
    }

    /// The rows are instanced draws: with instancing off, nothing has one.
    fn row_of(&self, slot: u32) -> Option<u32> {
        let instancing = self.renderer.instancing;
        instancing.then(|| self.statics.row(slot)).flatten()
    }

    fn hidden(&self, id: u32) -> bool {
        let pvs = self.pvs.as_ref();
        pvs.is_some_and(|pvs| self.rs.occlusion.hides(pvs, id))
    }

    /// The rows this camera's LODs hide, with how many objects they do, and those it lists to
    /// draw item by item.
    fn aside(&self) -> (Seen, u32, Vec<Listed<'a>>) {
        let (mut aside, mut hidden) = (self.statics.none_seen(), 0);
        let lod = self.view.lod;
        for o in lod.hidden().filter_map(|id| self.rs.brief(id)) {
            hidden += u32::from(self.renderer.camera_draws_brief(o, self.view.mask));
            if let Some(row) = self.row_of(o.slot) {
                aside.insert(row);
            }
        }
        let volumes = &self.renderer.proxy_volumes.holders;
        let dusting = self.renderer.particle_renderer.gpu.dusting(self.scene.id());
        let itemised = self.ringed.iter().chain(volumes).chain(&dusting).copied();
        let tinted = lod.tints().then(|| self.rs.objects());
        let tinted = tinted.into_iter().flatten();
        let tinted = tinted.filter(|(_, o)| o.levels.is_some()).map(|(id, _)| id);
        let mut listed = Vec::new();
        for (id, o) in itemised
            .chain(tinted)
            .chain(lod.levelled())
            .chain(lod.fading())
            .filter_map(|id| self.object(id))
        {
            if let Some(row) = self.row_of(o.slot) {
                aside.insert(row);
                listed.push((id, o, false));
            }
        }
        (aside, hidden, listed)
    }

    /// The rows it keeps; what has no row is added to `listed`.
    fn rows(&self, aside: &Seen, listed: &mut Vec<Listed<'a>>, tally: &mut Tally) -> Seen {
        let mut rows = self.statics.none_seen();
        let mut keep = |row: u32| {
            if !aside.contains(row as usize) && self.keeps(row, tally) {
                rows.insert(row);
            }
        };
        let mut others = Vec::new();
        let frustum = self.view.frustum;
        let unsure = self
            .rs
            .camera_candidates(frustum, |id, slot| match self.row_of(slot) {
                Some(row) => keep(row),
                None => others.push(id),
            });
        let Some(unsure) = unsure else {
            *listed = self.rs.objects().map(|(id, o)| (id, o, false)).collect();
            return rows;
        };
        let others = others.into_iter().filter(|&id| !self.view.lod.hides(id));
        let others = others.filter_map(|id| self.object(id));
        listed.extend(others.map(|(id, o)| (id, o, true)));
        for (id, o) in unsure.into_iter().filter_map(|id| self.object(id)) {
            let Some(row) = self.row_of(o.slot) else {
                listed.push((id, o, false));
                continue;
            };
            let (min, max) = self.statics.at(row).bounds;
            if frustum.intersects_aabb(min, max) {
                keep(row);
            }
        }
        listed.extend(self.rs.dynamic_objects().map(|(id, o)| (id, o, false)));
        rows
    }

    fn keeps(&self, row: u32, tally: &mut Tally) -> bool {
        let at = self.statics.at(row);
        if !rusty_scene::layer_in_mask(at.layer, self.view.mask) {
            return false;
        }
        tally.in_frustum += 1;
        if at.small(&self.view.small) {
            tally.small += 1;
            return false;
        }
        // No row is `outside_pvs`.
        let hidden = self.hidden(self.statics.id(row));
        tally.occluded += u32::from(hidden);
        !hidden
    }

    fn items(
        &self,
        mut listed: Vec<Listed<'a>>,
        tally: &mut Tally,
    ) -> Vec<(u32, &'a RenderObject, Bounds)> {
        listed.sort_unstable_by_key(|&(id, o, _)| (o.seq, id));
        listed.dedup_by_key(|&mut (id, _, _)| id);
        let (view, mut items) = (self.view, Vec::new());
        for (id, object, inside) in listed {
            if !self.renderer.camera_draws(object, view.mask) || view.lod.hides(id) {
                continue;
            }
            let bounds = self.renderer.object_bounds(self.scene, id, object);
            let outside = |(min, max): (Vec3, Vec3)| !view.frustum.intersects_aabb(min, max);
            if !inside && bounds.is_some_and(outside) {
                continue;
            }
            tally.in_frustum += 1;
            let small = |(min, max): (Vec3, Vec3)| {
                let centre = (min + max) * 0.5;
                view.small
                    .culls_by(object.small, centre, object.local_aabb, object.world)
            };
            if bounds.is_some_and(small) {
                tally.small += 1;
                continue;
            }
            if !object.outside_pvs() && self.hidden(id) && !self.ringed.contains(&id) {
                tally.occluded += 1;
                continue;
            }
            if object.resident && !object.slots.is_empty() {
                items.push((id, object, bounds));
            }
        }
        items
    }
}

#[cfg(test)]
#[path = "cull_tests.rs"]
pub(super) mod tests;
