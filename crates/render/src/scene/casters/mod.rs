mod bvh;

use crate::gpu::ops::{remade, KeptList};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) use bvh::{CasterIndex, Casts};
use glam::Mat4;
use rusty_core::collections::Map;

use super::{RenderObject, RenderScene};
use crate::passes::shadows::{casting_key, StaticsKey, UnbakedCasters};
use crate::Frustum;
use rusty_scene::{Scene, LAYER_COUNT};

/// Index entries an id, past which a list is walked.
pub(crate) const FEW: usize = 16;

/// Strays past which, plus an eighth of the entries, it is rebuilt.
const STRAYS: usize = 64;

#[derive(Default)]
pub(super) struct Gathering {
    index: CasterIndex,
    key: Option<StaticsKey>,
    build: u64,
    touches: u64,
    touched: BTreeMap<u32, u64>,
    dynamic: BTreeSet<u32>,
    unresident: BTreeSet<u32>,
    /// Shown objects by (static, layer), counted for a camera without a walk: `[0]` the moving.
    shown: [[u32; LAYER_COUNT]; 2],
    briefs: Map<u32, Brief>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Brief {
    pub slot: u32,
    pub layer: u8,
    pub shown: bool,
    pub is_static: bool,
}

impl Brief {
    pub(crate) fn of(o: &RenderObject) -> Self {
        Self {
            slot: o.slot,
            layer: o.layer,
            shown: o.shown,
            is_static: o.is_static,
        }
    }
}

impl Gathering {
    pub(super) fn set(&mut self, id: u32, object: Option<&RenderObject>) {
        self.dynamic.remove(&id);
        self.unresident.remove(&id);
        match object {
            Some(o) => self.briefs.insert(id, Brief::of(o)),
            None => self.briefs.remove(&id),
        };
        if let Some(o) = object {
            if !o.is_static {
                self.dynamic.insert(id);
            }
            if !o.resident {
                self.unresident.insert(id);
            }
        }
    }

    pub(super) fn count(&mut self, old: Option<&RenderObject>, new: Option<&RenderObject>) {
        if let Some(n) = old.and_then(|o| shown_slot(&mut self.shown, o)) {
            *n -= 1;
        }
        if let Some(n) = new.and_then(|o| shown_slot(&mut self.shown, o)) {
            *n += 1;
        }
    }

    pub(super) fn touch(&mut self, id: u32) {
        self.index.touch(id);
        self.recast(id);
    }

    /// Its shadow changed, not its bounds.
    fn recast(&mut self, id: u32) {
        self.touches += 1;
        self.touched.insert(id, self.touches);
    }

    pub(super) fn stale(&mut self) {
        self.key = None;
    }
}

#[derive(Clone, Copy)]
pub(crate) enum Near<'a> {
    Statics,
    /// All but the baked.
    PerFrame,
    /// Of the statics only these.
    Listed(&'a [u32]),
}

fn casts(unbaked: &UnbakedCasters, id: u32, o: &RenderObject) -> Casts {
    match unbaked.holds(id, o.casting.culls_small()) || o.moving {
        _ if !o.is_static || !o.casts_still => Casts::EachFrame,
        false => Casts::Baked,
        true if o.palette => Casts::Posed,
        true if o.reads_render_texture => Casts::EachFrame,
        true => Casts::ByView,
    }
}

fn shown_slot<'a>(shown: &'a mut [[u32; LAYER_COUNT]; 2], o: &RenderObject) -> Option<&'a mut u32> {
    let row = &mut shown[usize::from(o.is_static)];
    row.get_mut(usize::from(o.layer)).filter(|_| o.shown)
}

impl RenderScene {
    pub(super) fn recast_users(&mut self, material: &str) {
        for id in self.by_material.get(material).into_iter().flatten() {
            if self.objects[id].moving {
                self.casters.recast(*id);
            }
        }
    }

    pub(super) fn refold_casting(&mut self) {
        if self.casting.is_none() {
            let statics = self.objects().filter(|(_, o)| o.is_static);
            let statics = statics.map(|(id, o)| (id, &o.casting));
            self.casting = Some(casting_key(statics, &self.unbaked));
        }
    }

    pub(crate) fn statics_key(&self, scene: &Scene) -> StaticsKey {
        let casting = self.casting.expect("an extract folds the digest");
        (scene.id(), scene.world.static_revision(), casting)
    }

    pub(super) fn refresh_casters(&mut self, scene: &Scene) {
        let key = self.statics_key(scene);
        let index = &self.casters.index;
        let strayed = index.strays() > STRAYS + index.len() / 8;
        if self.casters.key != Some(key) || strayed {
            remade(KeptList::CasterIndex);
            let unbaked = &self.unbaked;
            let statics = self.objects().filter(|(_, o)| o.is_static);
            let statics = statics.map(|(id, o)| {
                let casts = match casts(unbaked, id, o) {
                    Casts::EachFrame if o.palette => Casts::Posed,
                    casts => casts,
                };
                ((id, o.slot), o.bounds, casts)
            });
            self.casters.index = CasterIndex::build(statics);
            self.casters.key = Some(key);
            self.casters.build = crate::lod::fresh_stamp();
            self.casters.touched.clear();
        }
    }

    pub(crate) fn casts(&self, id: u32, o: &RenderObject) -> Casts {
        casts(&self.unbaked, id, o)
    }

    pub(crate) fn caster_changes(&self) -> (u64, u64) {
        (self.casters.build, self.casters.touches)
    }

    pub(crate) fn touched_since(&self, touches: u64) -> impl Iterator<Item = u32> + '_ {
        let touched = self.casters.touched.iter();
        touched.filter_map(move |(&id, &at)| (at > touches).then_some(id))
    }

    pub(crate) fn any_per_frame_caster(&self) -> bool {
        let gathering = &self.casters;
        let index = &gathering.index;
        let listed = gathering.dynamic.iter().chain(index.each_frame());
        let listed = listed.chain(index.by_view()).copied();
        listed.chain(index.unanswered()).any(|id| {
            let object = self.objects.get(&id);
            object.is_some_and(|o| o.throws_shadow() && self.casts(id, o) != Casts::Baked)
        })
    }

    pub(crate) fn caster_index(&self) -> &CasterIndex {
        &self.casters.index
    }

    pub(crate) fn brief(&self, id: u32) -> Option<Brief> {
        self.casters.briefs.get(&id).copied()
    }

    pub(crate) fn casters_near(
        &self,
        view_projs: &[Mat4],
        from: Near,
        hides: impl Fn(u32) -> bool,
    ) -> Vec<(u32, &RenderObject)> {
        let gathering = &self.casters;
        let frustums = view_projs.iter().map(|&v| Frustum::from_view_proj(v));
        let frustums: Vec<Frustum> = frustums.collect();
        let index = &gathering.index;
        let mut ids = match from {
            Near::Statics => index.near(&frustums),
            Near::Listed(ids) if ids.len() * FEW <= index.len() => ids.to_vec(),
            Near::Listed(_) | Near::PerFrame => index.per_frame(&frustums),
        };
        if !matches!(from, Near::Statics) {
            ids.extend(&gathering.dynamic);
        }
        ids.extend(index.unanswered());
        ids.retain(|&id| !hides(id));
        ids.sort_unstable();
        ids.dedup();
        let mut near: Vec<(u32, &RenderObject)> = ids
            .into_iter()
            .filter_map(|id| self.objects.get(&id).map(|o| (id, o)))
            .collect();
        near.sort_unstable_by_key(|(_, o)| o.seq);
        near
    }

    /// Where a camera's cull starts: gives `inside` each static whose indexed bounds meet
    /// `frustum`, by (id, slot), and returns the statics the tree cannot answer for, each once.
    /// `None` before the first build.
    pub(crate) fn camera_candidates(
        &self,
        frustum: &Frustum,
        mut inside: impl FnMut(u32, u32),
    ) -> Option<Vec<u32>> {
        self.casters.key?;
        let index = &self.casters.index;
        index.visit(frustum, |e| inside(index.id(e), index.slot(e)));
        let mut unsure: Vec<u32> = index.unanswered().collect();
        unsure.sort_unstable();
        unsure.dedup();
        Some(unsure)
    }

    /// The shown objects a camera of culling `mask` would test, the moving ones only
    /// `with_moving`.
    pub(crate) fn shown_in(&self, mask: u32, with_moving: bool) -> u32 {
        let rows = &self.casters.shown[usize::from(!with_moving)..];
        let in_mask = |(layer, n): (usize, &u32)| (mask >> layer & 1 == 1).then_some(*n);
        let counts = rows.iter().flat_map(|row| row.iter().enumerate());
        counts.filter_map(in_mask).sum()
    }

    pub(crate) fn walls(&self) -> bool {
        let mut unresident = self.casters.unresident.iter();
        unresident.all(|&id| !self.occlusion.occludes(id))
    }
}

#[cfg(test)]
mod gather_gpu_tests;
