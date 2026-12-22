use std::collections::BTreeMap;
use std::ops::Range;

use glam::Vec3;

use super::{BatchKey, DrawItem};
use crate::scene::StaticRun;

pub(crate) fn view_depth(pos: Vec3, cam_pos: Vec3, cam_fwd: Vec3) -> f32 {
    (pos - cam_pos).dot(cam_fwd)
}

/// Order `items` (each paired with its [`view_depth`]) farthest first, so nearer
/// blended surfaces draw over farther ones. Stable: equal depths keep their order.
pub(crate) fn back_to_front<T>(items: &mut [(T, f32)]) {
    items.sort_by(|a, b| b.1.total_cmp(&a.1));
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TransparentOrder {
    pub priority: i32,
    pub depth: f32,
}

/// HDRP: a lower priority draws first, so a higher one lands on top whatever its depth.
pub(crate) fn transparent_order<T>(items: &mut [(T, TransparentOrder)]) {
    items.sort_by(|a, b| {
        let (a, b) = (a.1, b.1);
        a.priority
            .cmp(&b.priority)
            .then(b.depth.total_cmp(&a.depth))
    });
}

/// Buckets per doubling of depth: each spans about 19% of its distance, so the
/// order is finer near the camera.
const BUCKETS_PER_OCTAVE: f32 = 4.0;

/// Metres: a solid nearer than this (beside or behind the camera) shares the first bucket.
const NEAREST: f32 = 0.05;

pub(crate) fn depth_bucket(depth: f32) -> i32 {
    // `max` returns NEAREST for a NaN depth too.
    (depth.max(NEAREST).log2() * BUCKETS_PER_OCTAVE).floor() as i32
}

/// The last starts 2.4 km out.
const BUCKETS: usize = 64;

pub(crate) fn nearest_first(rows: impl Iterator<Item = (u32, f32)>) -> Vec<u32> {
    let first = depth_bucket(NEAREST);
    let last = first + BUCKETS as i32 - 1;
    let bucket = |depth| (depth_bucket(depth).min(last) - first) as usize;
    let rows: Vec<(u32, usize)> = rows.map(|(row, depth)| (row, bucket(depth))).collect();
    let mut starts = [0; BUCKETS + 1];
    for &(_, bucket) in &rows {
        starts[bucket + 1] += 1;
    }
    for at in 1..BUCKETS {
        starts[at] += starts[at - 1];
    }
    let mut ordered = vec![0; rows.len()];
    for (row, bucket) in rows {
        ordered[starts[bucket]] = row;
        starts[bucket] += 1;
    }
    ordered
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum OpaqueOrder {
    #[default]
    Unranked,
    OwnDepthFirst,
}

impl OpaqueOrder {
    /// The order for a forward pass that is `primed` or not.
    pub(crate) fn primed(primed: bool) -> Self {
        match primed {
            true => Self::OwnDepthFirst,
            false => Self::Unranked,
        }
    }

    pub(super) fn rank(self, key: &BatchKey) -> u8 {
        match self {
            Self::Unranked => 0,
            Self::OwnDepthFirst => u8::from(key.in_prepass()),
        }
    }
}

pub(super) struct Run {
    pub key: BatchKey,
    pub statics: Vec<Range<usize>>,
    pub items: Vec<DrawItem>,
    nearest: i32,
}

pub(super) fn front_to_back(of: (Vec<StaticRun>, Vec<DrawItem>), order: OpaqueOrder) -> Vec<Run> {
    let mut runs = by_key_then_depth(of);
    runs.sort_by_key(|run| (order.rank(&run.key), run.nearest));
    runs
}

fn by_key_then_depth((statics, items): (Vec<StaticRun>, Vec<DrawItem>)) -> Vec<Run> {
    let mut keys: BTreeMap<BatchKey, usize> = BTreeMap::new();
    let mut runs: Vec<Run> = Vec::new();
    let mut run_of = |runs: &mut Vec<Run>, key: BatchKey| {
        *keys.entry(key).or_insert_with(|| {
            runs.push(Run {
                key,
                statics: Vec::new(),
                items: Vec::new(),
                nearest: i32::MAX,
            });
            runs.len() - 1
        })
    };
    for kept in statics {
        let at = run_of(&mut runs, kept.key);
        let run = &mut runs[at];
        run.nearest = run.nearest.min(depth_bucket(kept.nearest));
        run.statics.push(kept.instances);
    }
    let mut last: Option<(BatchKey, usize)> = None;
    for item in items {
        let at = match last.filter(|(key, _)| *key == item.key) {
            Some((_, at)) => at,
            None => run_of(&mut runs, item.key),
        };
        last = Some((item.key, at));
        runs[at].items.push(item);
    }
    for run in &mut runs {
        run.items.sort_by(|a, b| a.depth.total_cmp(&b.depth));
        let buckets = run.items.iter().map(|item| depth_bucket(item.depth));
        run.nearest = buckets.fold(run.nearest, i32::min);
    }
    runs.sort_by_key(|run| run.key);
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gathering_by_key_orders_as_a_stable_sort_by_key_then_depth() {
        let meshes = ["Wall", "Crate", "Barrel"];
        let items = || {
            (0..60u32).map(|i| {
                let depth = [3.0, 1.0, 1.0, f32::NAN, 2.0][(i * 7 % 5) as usize];
                super::super::tests::at(meshes[(i * 5 % 3) as usize], i as f32, depth)
            })
        };
        let mut sorted: Vec<DrawItem> = items().collect();
        sorted.sort_by(|a, b| a.key.cmp(&b.key).then(a.depth.total_cmp(&b.depth)));
        let tag = |v: Vec<DrawItem>| v.iter().map(|d| d.instance.object).collect::<Vec<_>>();
        let runs = by_key_then_depth((Vec::new(), items().collect()));
        let gathered = runs.into_iter().flat_map(|run| run.items).collect();
        assert_eq!(tag(gathered), tag(sorted));
        assert!(by_key_then_depth((Vec::new(), Vec::new())).is_empty());
    }

    #[test]
    fn farthest_first_along_the_view_axis() {
        let (eye, fwd) = (Vec3::ZERO, Vec3::NEG_Z);
        let mut items: Vec<(&str, f32)> = [("near", -1.0), ("far", -9.0), ("mid", -4.0)]
            .into_iter()
            .map(|(name, z)| (name, view_depth(Vec3::new(3.0, 0.0, z), eye, fwd)))
            .collect();
        back_to_front(&mut items);
        let order: Vec<_> = items.iter().map(|i| i.0).collect();
        assert_eq!(order, ["far", "mid", "near"]);
    }

    fn order(items: &[(&'static str, TransparentOrder)]) -> Vec<&'static str> {
        let mut items = items.to_vec();
        transparent_order(&mut items);
        items.iter().map(|i| i.0).collect()
    }

    fn at(priority: i32, depth: f32) -> TransparentOrder {
        TransparentOrder { priority, depth }
    }

    #[test]
    fn priority_orders_before_depth() {
        let items = [
            ("near", at(-1, 2.0)),
            ("far", at(0, 9.0)),
            ("mid", at(0, 4.0)),
        ];
        assert_eq!(order(&items), ["near", "far", "mid"]);
        let items = [("high", at(50, 9.0)), ("low", at(-50, 1.0))];
        assert_eq!(order(&items), ["low", "high"]);
    }

    #[test]
    fn equal_keys_keep_the_order_they_came_in() {
        let items = [
            ("glass", at(0, 5.0)),
            ("liquid", at(0, 5.0)),
            ("cork", at(0, 5.0)),
        ];
        assert_eq!(order(&items), ["glass", "liquid", "cork"]);
        let items = [("liquid", at(0, 5.0)), ("glass", at(0, 5.0))];
        assert_eq!(order(&items), ["liquid", "glass"]);
    }
}
