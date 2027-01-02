use std::ops::Range;
use std::sync::Arc;

use glam::Vec3;

use super::{Row, Statics, NONE};
use crate::draw::batch::sort::view_depth;
use crate::draw::batch::BatchKey;
use crate::gpu::textures::streaming::{NearView, Worn};
use crate::ibl::reflection_probes::ProbeArray;
use crate::lod::mesh_levels::{gloss, LevelPick};
use crate::motion::MotionHistory;
use crate::scene::SlotTable;
use crate::{InstanceData, MaterialData, SmallObjectCull};

/// The rows one camera keeps, a bit each.
#[derive(Clone, Default)]
pub(crate) struct Seen(Vec<u64>);

impl Seen {
    pub(super) fn none(rows: usize) -> Self {
        Self(vec![0; rows.div_ceil(64)])
    }

    pub(crate) fn insert(&mut self, row: u32) {
        self.0[row as usize / 64] |= 1 << (row % 64);
    }

    pub(super) fn remove(&mut self, row: u32) {
        self.0[row as usize / 64] &= !(1 << (row % 64));
    }

    pub(crate) fn contains(&self, row: usize) -> bool {
        self.0
            .get(row / 64)
            .is_some_and(|w| w >> (row % 64) & 1 == 1)
    }

    /// Ascending, so rows a camera orders alike keep one order.
    pub(crate) fn rows(&self) -> impl Iterator<Item = u32> + '_ {
        self.0.iter().enumerate().flat_map(|(at, &word)| {
            let mut left = word;
            std::iter::from_fn(move || {
                let bit = (left != 0).then(|| left.trailing_zeros())?;
                left &= left - 1;
                Some(at as u32 * 64 + bit)
            })
        })
    }
}

/// One kept batch's visible instances.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StaticRun {
    pub key: BatchKey,
    /// The least view depth among them.
    pub nearest: f32,
    pub worn: Worn,
    /// Into [`StaticRuns::instances`].
    pub instances: Range<usize>,
}

#[derive(Default)]
pub(crate) struct StaticRuns {
    pub instances: Vec<InstanceData>,
    pub runs: Vec<StaticRun>,
}

type Records = SlotTable<MaterialData>;
type Tested = Vec<(u32, (Vec3, Vec3))>;

/// Each run, counted, gets its empty place after the last one's; gives the count of them all.
fn place(runs: &mut [StaticRun]) -> usize {
    runs.iter_mut().fold(0, |first, run| {
        let end = first + run.instances.len();
        run.instances = first..first;
        end
    })
}

impl Row {
    pub(in crate::scene) fn small(&self, cull: &SmallObjectCull) -> bool {
        let (min, max) = self.bounds;
        cull.culls_sized(self.small, (min + max) * 0.5, || self.size)
    }
}

impl Statics {
    pub(in crate::scene) fn none_seen(&self) -> Seen {
        Seen::none(self.rows.len())
    }

    pub(in crate::scene) fn at(&self, row: u32) -> &Row {
        &self.rows[row as usize]
    }

    /// Takes out of `seen` the rows `history` last drew elsewhere, for the item path to give
    /// their motion. Only a rebuild can leave one.
    pub(in crate::scene) fn take_moved(
        &self,
        seen: &mut Seen,
        history: &MotionHistory,
    ) -> Vec<u32> {
        if history.drew(&self.poses) {
            return Vec::new();
        }
        let moved = |&row: &u32| {
            let last = history.pose(self.id(row));
            last.is_some_and(|p| p.model != self.poses.world(row as usize))
        };
        let rows: Vec<u32> = seen.rows().filter(moved).collect();
        rows.iter().for_each(|&row| seen.remove(row));
        rows
    }

    pub(in crate::scene) fn record(&self, seen: Seen, history: &mut MotionHistory) {
        history.record_statics(Arc::clone(&self.poses), seen);
    }

    fn follow(&mut self, probes: &ProbeArray) {
        if self.generation == 0 || self.probes != probes.active() {
            self.probes = probes.active().to_vec();
            self.generation += 1;
        }
    }

    fn pick_draws(&self, at: u32, records: &Records, picks: &mut LevelPick) -> Range<usize> {
        let row = self.at(at);
        let full = row.draws.start as usize..row.draws.end as usize;
        let Some(levels) = &row.levels else {
            return full;
        };
        let object = (self.id(at), row.slot);
        let worn = self.batched(full.clone());
        let gloss = gloss(worn.map(|(batch, _)| records.get(self.batches[batch as usize].record)));
        let level = picks.of(object, levels, (Some(row.bounds), (row.scale, gloss)));
        if level == 0 {
            return full;
        }
        let first = full.start + level * full.len();
        let drawn = first..first + full.len();
        let indices = |&(batch, _): &(u32, [f32; 2])| match self.batches.get(batch as usize) {
            Some(key) => key.indices,
            None => (0..0).into(),
        };
        for (full, drawn) in self.draws[full].iter().zip(&self.draws[drawn.clone()]) {
            picks.note(indices(full), indices(drawn));
        }
        drawn
    }

    fn batched(&self, draws: Range<usize>) -> impl Iterator<Item = (u32, [f32; 2])> + '_ {
        let draws = self.draws[draws].iter().copied();
        draws.filter(|&(batch, _)| batch != NONE)
    }

    fn wear(&self, (at, draws): (u32, Range<usize>), near: &NearView, runs: &mut [StaticRun]) {
        let row = self.at(at);
        let world = self.poses.world(at as usize);
        let mut part = near.part(row.bounds, Some((row.local, world)));
        for (batch, metres) in self.batched(draws) {
            runs[batch as usize].worn.add(&mut part, metres);
        }
    }

    pub(in crate::scene) fn runs(
        &mut self,
        seen: &Seen,
        ((eye, forward), near): ((Vec3, Vec3), Option<&NearView>),
        (probes, records): (&ProbeArray, &Records),
        (mut tested, picks): (Option<&mut Tested>, &mut LevelPick),
    ) -> (StaticRuns, u32) {
        self.follow(probes);
        let run = |&key: &BatchKey| StaticRun {
            key,
            nearest: f32::INFINITY,
            worn: Worn::default(),
            instances: 0..0,
        };
        let mut runs: Vec<StaticRun> = self.batches.iter().map(run).collect();
        let mut visible = 0;
        for at in seen.rows() {
            let draws = self.pick_draws(at, records, picks);
            let row = &self.rows[at as usize];
            let (min, max) = row.bounds;
            let centre = (min + max) * 0.5;
            let (pick, made) = &mut self.picks[at as usize];
            if *made != self.generation {
                (*pick, *made) = (probes.probe_for(centre), self.generation);
            }
            let pick = *pick;
            let depth = view_depth(centre, eye, forward);
            if let Some(near) = near {
                self.wear((at, draws.clone()), near, &mut runs);
            }
            for &(batch, _) in self.draws[draws].iter().filter(|d| d.0 != NONE) {
                let run = &mut runs[batch as usize];
                // Their count, until each has its place below.
                run.instances.end += 1;
                run.nearest = run.nearest.min(depth);
                self.ordering.push(depth, (batch, row.slot, pick));
            }
            if let Some(tested) = tested.as_deref_mut() {
                tested.push((row.slot, row.bounds));
            }
            visible += 1;
        }
        let mut instances = vec![InstanceData::IDENTITY; place(&mut runs)];
        // Front to back inside each batch too, or its far instances are shaded and then covered.
        for &(batch, slot, reflection_probe) in self.ordering.sorted() {
            let run = &mut runs[batch as usize].instances;
            instances[run.end] = InstanceData {
                reflection_probe,
                ..InstanceData::of(slot)
            };
            run.end += 1;
        }
        runs.retain(|run| !run.instances.is_empty());
        (StaticRuns { instances, runs }, visible)
    }
}
