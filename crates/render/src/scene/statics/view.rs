use std::ops::Range;
use std::sync::Arc;

use glam::Vec3;

use super::{Row, Statics};
use crate::draw::batch::sort::{nearest_first, view_depth};
use crate::draw::batch::BatchKey;
use crate::ibl::reflection_probes::ProbeArray;
use crate::motion::MotionHistory;
use crate::{InstanceData, SmallObjectCull};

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
    /// The largest share of the view's height one covers.
    pub share: f32,
    /// Into [`StaticRuns::instances`].
    pub instances: Range<usize>,
}

#[derive(Default)]
pub(crate) struct StaticRuns {
    pub instances: Vec<InstanceData>,
    pub runs: Vec<StaticRun>,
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

    pub(in crate::scene) fn runs(
        &mut self,
        seen: &Seen,
        ((eye, forward), small): ((Vec3, Vec3), &SmallObjectCull),
        probes: &ProbeArray,
        mut tested: Option<&mut Vec<(u32, (Vec3, Vec3))>>,
    ) -> (StaticRuns, u32) {
        self.follow(probes);
        let mut runs = Vec::with_capacity(self.batches.len());
        let mut end = 0;
        for &(key, rows) in &self.batches {
            runs.push(StaticRun {
                key,
                nearest: f32::INFINITY,
                share: 0.0,
                instances: end..end,
            });
            end += rows as usize;
        }
        let mut instances = vec![InstanceData::IDENTITY; end];
        let centre = |at: u32| {
            let (min, max) = self.rows[at as usize].bounds;
            (min + max) * 0.5
        };
        // Front to back inside each batch too, or its far instances are shaded and then covered.
        let depths = seen
            .rows()
            .map(|at| (at, view_depth(centre(at), eye, forward)));
        let ordered = nearest_first(depths);
        let visible = ordered.len() as u32;
        for at in ordered {
            let row = &self.rows[at as usize];
            let (min, max) = row.bounds;
            let centre = (min + max) * 0.5;
            let (pick, made) = &mut self.picks[at as usize];
            if *made != self.generation {
                (*pick, *made) = (probes.probe_for(centre), self.generation);
            }
            let instance = InstanceData {
                reflection_probe: *pick,
                ..InstanceData::of(row.slot)
            };
            let depth = view_depth(centre, eye, forward);
            let share = small.share(centre, (max - min).max_element());
            for &batch in &self.draws[row.draws.start as usize..row.draws.end as usize] {
                let run = &mut runs[batch as usize];
                run.nearest = run.nearest.min(depth);
                run.share = run.share.max(share.unwrap_or_default());
                instances[run.instances.end] = instance;
                run.instances.end += 1;
            }
            if let Some(tested) = tested.as_deref_mut() {
                tested.push((row.slot, row.bounds));
            }
        }
        runs.retain(|run| !run.instances.is_empty());
        (StaticRuns { instances, runs }, visible)
    }
}
