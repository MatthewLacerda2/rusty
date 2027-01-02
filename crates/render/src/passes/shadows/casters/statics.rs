//! What each static casts, kept until the index no longer answers for it: a turning sun's sweep
//! reads only the statics new to it. What the camera decides (LOD, size, its mesh's level) is
//! asked each sweep.

use std::collections::BTreeMap;
use std::ops::Range;

use glam::Mat4;

use super::cull::Candidate;
use super::gather::{run_at, runs_of, Worn};
use super::{CasterFrame, Gather};
use crate::gpu::ops::{remade, KeptList};
use crate::lod::LodSelection;
use crate::scene::{Casts, FEW};
use crate::Frustum;

/// Statics past which, and past [`SLACK`] times what the last sweep drew from, it starts over.
const MANY: usize = 16_384;
const SLACK: usize = 4;

const UNREAD: u32 = u32::MAX;
const NOTHING: u32 = u32::MAX - 1;

fn outgrown(rows: usize, picked: usize) -> bool {
    rows > MANY.max(SLACK * picked)
}

struct Row {
    entry: u32,
    id: u32,
    casts: Casts,
    levelled: bool,
    runs: Range<usize>,
}

#[derive(Default)]
pub(in crate::passes::shadows) struct KeptStatics {
    build: u64,
    candidates: Vec<Candidate>,
    /// By draw key, but for the newest: batching sorts a volume's again.
    rows: Vec<Row>,
    sorted: usize,
    /// By index entry: its row.
    by_entry: Vec<u32>,
    /// The class each clip's record was read under.
    reps: BTreeMap<u32, u32>,
    picked: usize,
}

/// Each volume's rows.
pub(super) type Picked = Vec<Vec<u32>>;

impl KeptStatics {
    /// The statics the index answers for; the rest are `Near::Statics` of no view.
    pub(super) fn pick(&mut self, frame: &CasterFrame, gather: &Gather, views: &[Mat4]) -> Picked {
        self.follow(frame);
        let index = frame.objects.caster_index();
        let mut picked = Picked::default();
        let held = self.rows.len();
        for &view in views {
            let mut met = Vec::new();
            index.visit(&Frustum::from_view_proj(view), |e| {
                if self.by_entry[e as usize] == UNREAD {
                    self.by_entry[e as usize] = self.read(frame, e);
                }
                if self.by_entry[e as usize] != NOTHING {
                    met.push(e);
                }
            });
            picked.push(met);
        }
        if self.rows.len() > held {
            remade(KeptList::CasterIndex);
        }
        if self.rows.len() - self.sorted > self.sorted / FEW {
            self.sort();
        }
        self.picked = picked.iter().map(Vec::len).sum();
        let finest = LodSelection::finest(&frame.objects.lod_groups);
        for volume in &mut picked {
            volume
                .iter_mut()
                .for_each(|e| *e = self.by_entry[*e as usize]);
            volume.retain(|&row| self.takes(frame, gather, &finest, row));
            volume.sort_unstable();
        }
        picked
    }

    pub(super) fn of<'a>(
        &'a self,
        picked: &'a Picked,
        volume: usize,
    ) -> impl Iterator<Item = &'a Candidate> {
        let rows = picked.get(volume).into_iter().flatten();
        rows.flat_map(|&row| &self.candidates[self.rows[row as usize].runs.clone()])
    }

    fn follow(&mut self, frame: &CasterFrame) {
        let (build, _) = frame.objects.caster_changes();
        let mut reps = self.reps.iter();
        let shared_anew = reps.any(|(&record, &rep)| frame.records.rep(record) != rep);
        if self.build != build || shared_anew || outgrown(self.rows.len(), self.picked) {
            *self = Self {
                build,
                by_entry: vec![UNREAD; frame.objects.caster_index().len()],
                ..Self::default()
            };
        }
    }

    fn read(&mut self, frame: &CasterFrame, entry: u32) -> u32 {
        let id = frame.objects.caster_index().id(entry);
        let Some(object) = frame.objects.object(id).filter(|o| o.throws_shadow()) else {
            return NOTHING;
        };
        let casts = frame.objects.casts(id, object);
        if matches!(casts, Casts::EachFrame | Casts::Posed) {
            return NOTHING;
        }
        // It has no bounds to index.
        debug_assert!(!object.palette);
        let records = object.shadow_runs.iter().filter_map(|(_, (clip, _))| {
            let record = clip.as_ref()?.clip.record?;
            Some((record, frame.records.rep(record)))
        });
        self.reps.extend(records);
        let first = self.candidates.len();
        let runs = runs_of(frame, (id, object), object.bounds, Worn::default());
        self.candidates.extend(runs);
        if self.candidates.len() == first {
            return NOTHING;
        }
        self.rows.push(Row {
            entry,
            id,
            casts,
            levelled: object.levels.is_some(),
            runs: first..self.candidates.len(),
        });
        self.rows.len() as u32 - 1
    }

    fn sort(&mut self) {
        let key = |row: &Row| &self.candidates[row.runs.start].key;
        self.rows.sort_by(|a, b| key(a).cmp(key(b)));
        for (at, row) in (0..).zip(&self.rows) {
            self.by_entry[row.entry as usize] = at;
        }
        self.sorted = self.rows.len();
    }

    fn takes(
        &mut self,
        frame: &CasterFrame,
        gather: &Gather,
        finest: &LodSelection,
        row: u32,
    ) -> bool {
        let Row {
            id,
            casts,
            levelled,
            runs,
            ..
        } = &self.rows[row as usize];
        if gather.level_of(*id, *casts, finest).is_none() {
            return false;
        }
        let by_view = *casts == Casts::ByView;
        let asked = by_view || *levelled;
        let Some(object) = frame.objects.object(*id).filter(|_| asked) else {
            return true;
        };
        let runs = &mut self.candidates[runs.clone()];
        let bounds = runs[0].bounds;
        let small = by_view && frame.culls_small(object, bounds);
        let level = frame.level((*id, object), bounds, &[]);
        for (c, (full, _)) in runs.iter_mut().zip(&object.shadow_runs) {
            c.small = small;
            c.key.indices = run_at(object, level, full);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_world_crossed_is_let_go_and_a_dense_view_is_kept() {
        assert!(!outgrown(MANY, 0), "a level's worth, whatever is drawn");
        assert!(outgrown(MANY + 1, 0));
        assert!(!outgrown(MANY * 2, MANY), "a sweep that draws from most");
        assert!(outgrown(MANY * SLACK + 1, MANY));
    }
}
