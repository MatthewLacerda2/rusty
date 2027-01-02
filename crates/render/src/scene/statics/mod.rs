//! A static opaque object's draws, kept until it changes: a camera pays its visibility test,
//! its depth bucket and its instance, no draw item.

mod view;

use crate::gpu::ops::{remade, KeptList};
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
use std::sync::Arc;

use glam::{Mat4, Vec3};

pub(crate) use view::{Seen, StaticRun, StaticRuns};

use super::RenderObject;
use crate::draw::batch::nearest_first::NearestFirst;
use crate::draw::batch::BatchKey;
use crate::lod::max_scale;
use crate::lod::mesh_levels::MeshLevels;
use crate::SmallLimits;
use rusty_scene::ReflectionProbe;

const NONE: u32 = u32::MAX;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Row {
    pub bounds: (Vec3, Vec3),
    pub slot: u32,
    pub layer: u8,
    small: SmallLimits,
    local: (Vec3, Vec3),
    /// Its longest local side, scaled.
    size: f32,
    scale: f32,
    levels: Option<Arc<MeshLevels>>,
    /// Into [`Statics::draws`]; each coarser level's follow.
    draws: Range<u32>,
}

/// Where each row's object stands, for a view's motion history.
#[derive(Debug, Default)]
pub(crate) struct Poses {
    /// By row, ascending.
    ids: Vec<u32>,
    worlds: Vec<Mat4>,
}

impl Poses {
    pub(crate) fn row_of(&self, id: u32) -> Option<usize> {
        self.ids.binary_search(&id).ok()
    }

    pub(crate) fn world(&self, row: usize) -> Mat4 {
        self.worlds[row]
    }

    #[cfg(test)]
    pub(crate) fn of(poses: &[(u32, Mat4)]) -> Self {
        let (ids, worlds) = poses.iter().copied().unzip();
        Self { ids, worlds }
    }
}

#[derive(Default)]
pub(crate) struct Statics {
    rows: Vec<Row>,
    /// By object slot: its row, or `NONE`.
    row_of: Vec<u32>,
    poses: Arc<Poses>,
    /// Batch or `NONE`, and `uv_metres`, by row, level and slot.
    draws: Vec<(u32, [f32; 2])>,
    batches: Vec<BatchKey>,
    /// Changed since the build.
    pending: BTreeSet<u32>,
    probes: Vec<ReflectionProbe>,
    /// By row: its pick, and the `generation` of `probes` it was made under.
    picks: Vec<(u32, u32)>,
    generation: u32,
    /// Each draw's batch, slot, probe.
    ordering: NearestFirst<(u32, u32, u32)>,
}

fn keepable(o: &RenderObject) -> Option<(Vec3, Vec3)> {
    let drawn = o.is_static && o.shown && o.resident && !o.slots.is_empty();
    let plain = !o.palette && !o.moving && o.slots.iter().all(|s| !s.transparent);
    let finite = |b: &(Vec3, Vec3)| b.0.is_finite() && b.1.is_finite();
    o.bounds.filter(|b| drawn && plain && finite(b))
}

impl Statics {
    /// The object changed: no row answers for it until the next build.
    pub(super) fn touch(&mut self, id: u32, slot: u32) {
        if let Some(row) = self.row_of.get_mut(slot as usize) {
            *row = NONE;
        }
        self.pending.insert(id);
    }

    pub(super) fn row(&self, slot: u32) -> Option<u32> {
        let row = *self.row_of.get(slot as usize)?;
        (row != NONE).then_some(row)
    }

    pub(super) fn refresh(&mut self, objects: &BTreeMap<u32, RenderObject>) {
        if self.pending.len() * 8 > self.rows.len().max(objects.len() / 8) {
            self.build(objects);
        }
    }

    fn build(&mut self, objects: &BTreeMap<u32, RenderObject>) {
        remade(KeptList::StaticDraws);
        *self = Self::default();
        let mut poses = Poses::default();
        let mut known: BTreeMap<BatchKey, u32> = BTreeMap::new();
        let mut last = None;
        for (&id, o) in objects {
            let Some(bounds) = keepable(o) else {
                continue;
            };
            let first = self.draws.len() as u32;
            let coarser = o.levels.as_ref().map_or(0, |levels| levels.count());
            for (level, slot) in (0..=coarser).flat_map(|l| o.slots.iter().map(move |s| (l, s))) {
                let mut key = slot.key;
                if let Some(levels) = &o.levels {
                    key.indices = levels.run(level, key.indices);
                }
                let batch = match last {
                    _ if key.indices.len() == 0 => NONE,
                    Some((last, batch)) if last == key => batch,
                    _ => *known.entry(key).or_insert_with(|| {
                        self.batches.push(key);
                        self.batches.len() as u32 - 1
                    }),
                };
                last = Some((key, batch));
                self.draws.push((batch, slot.uv_metres));
            }
            let at = o.slot as usize;
            if self.row_of.len() <= at {
                self.row_of.resize(at + 1, NONE);
            }
            self.row_of[at] = self.rows.len() as u32;
            let (min, max) = o.local_aabb;
            self.rows.push(Row {
                bounds,
                slot: o.slot,
                layer: o.layer,
                small: o.small,
                local: o.local_aabb,
                size: (max - min).max_element() * max_scale(o.world),
                scale: max_scale(o.world),
                levels: o.levels.clone(),
                draws: first..first + o.slots.len() as u32,
            });
            poses.ids.push(id);
            poses.worlds.push(o.world);
        }
        self.picks = vec![(0, 0); self.rows.len()];
        self.poses = Arc::new(poses);
    }

    pub(super) fn id(&self, row: u32) -> u32 {
        self.poses.ids[row as usize]
    }
}

#[cfg(test)]
mod causes_gpu_tests;
#[cfg(test)]
mod inputs_gpu_tests;
#[cfg(test)]
mod levels_gpu_tests;
#[cfg(test)]
mod needs_gpu_tests;
#[cfg(test)]
mod order_gpu_tests;
#[cfg(test)]
pub(super) mod tests;
#[cfg(test)]
mod view_gpu_tests;
