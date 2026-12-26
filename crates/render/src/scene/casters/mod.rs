mod bvh;

use crate::gpu::ops::{remade, KeptList};
use std::collections::BTreeSet;

pub(crate) use bvh::CasterIndex;
use bvh::Casts;
use glam::Mat4;
use rusty_core::collections::Map;

use super::{RenderObject, RenderScene};
use crate::passes::shadows::{casting_key, StaticsKey, UnbakedCasters};
use crate::Frustum;
use rusty_scene::{Scene, LAYER_COUNT};

/// Strays past which, plus an eighth of the entries, the BVH is rebuilt.
const STRAYS: usize = 64;

#[derive(Default)]
pub(super) struct Gathering {
    index: CasterIndex,
    key: Option<StaticsKey>,
    dynamic: BTreeSet<u32>,
    unresident: BTreeSet<u32>,
    /// Shown objects by (static, layer), so a camera counts the objects it would test without
    /// walking them: `[0]` the moving ones, `[1]` the static.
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
    }

    pub(super) fn stale(&mut self) {
        self.key = None;
    }
}

fn baked(unbaked: &UnbakedCasters, id: u32, o: &RenderObject) -> bool {
    o.is_static && !o.moving && !unbaked.holds(id, o.casting.culls_small())
}

fn shown_slot<'a>(shown: &'a mut [[u32; LAYER_COUNT]; 2], o: &RenderObject) -> Option<&'a mut u32> {
    let row = &mut shown[usize::from(o.is_static)];
    row.get_mut(usize::from(o.layer)).filter(|_| o.shown)
}

impl RenderScene {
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
                let casts = match (!baked(unbaked, id, o), o.palette) {
                    (false, _) => Casts::Baked,
                    (true, false) => Casts::EachFrame,
                    (true, true) => Casts::Posed,
                };
                ((id, o.slot), o.bounds, casts)
            });
            self.casters.index = CasterIndex::build(statics);
            self.casters.key = Some(key);
        }
    }

    pub(crate) fn casts_from_bake(&self, id: u32, o: &RenderObject) -> bool {
        baked(&self.unbaked, id, o)
    }

    pub(crate) fn any_per_frame_caster(&self) -> bool {
        let gathering = &self.casters;
        let index = &gathering.index;
        let listed = gathering.dynamic.iter().chain(index.each_frame()).copied();
        listed.chain(index.unanswered()).any(|id| {
            let object = self.objects.get(&id);
            object.is_some_and(|o| o.throws_shadow() && !self.casts_from_bake(id, o))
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
        baked: bool,
        hides: impl Fn(u32) -> bool,
    ) -> Vec<(u32, &RenderObject)> {
        let gathering = &self.casters;
        let frustums = view_projs.iter().map(|&v| Frustum::from_view_proj(v));
        let frustums: Vec<Frustum> = frustums.collect();
        let mut ids = match baked {
            true => gathering.index.near(&frustums),
            false => {
                let mut ids = gathering.index.per_frame(&frustums);
                ids.extend(gathering.dynamic.iter().copied());
                ids
            }
        };
        ids.extend(gathering.index.unanswered());
        ids.retain(|&id| !hides(id));
        // Overlapping volumes each name what they share: once is enough to look it up.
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
