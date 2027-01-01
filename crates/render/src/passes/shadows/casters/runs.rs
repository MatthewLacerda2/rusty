use std::ops::Range;

use super::super::clips::CasterClip;
use super::{CasterBatch, CasterData, CasterKey};
use crate::scene::SlotDraw;
use rusty_components::RenderFace;

pub(crate) type SlotCast = (Option<CasterClip>, RenderFace);

pub(crate) type ShadowRun = (Range<u32>, SlotCast);

pub(crate) fn shadow_runs(slots: &[SlotDraw]) -> Vec<ShadowRun> {
    let casts = slots
        .iter()
        .map(|s| (s.key.indices.range(), (s.clip, s.face)));
    join_alike(casts)
}

pub(super) fn join_alike<T: PartialEq>(
    runs: impl IntoIterator<Item = (Range<u32>, T)>,
) -> Vec<(Range<u32>, T)> {
    let mut out: Vec<(Range<u32>, T)> = Vec::new();
    for (indices, clip) in runs {
        match out.last_mut() {
            Some((last, c)) if last.end == indices.start && *c == clip => {
                last.end = indices.end;
            }
            _ => out.push((indices, clip)),
        }
    }
    out
}

/// Appends the casters' instances to `matrices`, which the batches index.
pub(super) fn batch_casters(
    mut casters: Vec<(&CasterKey, &CasterData)>,
    instancing: bool,
    matrices: &mut Vec<CasterData>,
) -> Vec<CasterBatch> {
    // Stable, so scene order holds within a run; with instancing off, one draw a caster.
    if instancing {
        casters.sort_by_key(|&(key, _)| key);
    }
    matrices.reserve(casters.len());
    let mut batches: Vec<CasterBatch> = Vec::new();
    for (key, caster) in casters {
        let index = matrices.len() as u32;
        matrices.push(*caster);
        match batches.last_mut() {
            Some(run) if instancing && run.key == *key => run.instances.end = index + 1,
            _ => batches.push(CasterBatch {
                key: key.clone(),
                instances: index..index + 1,
                record: 0,
            }),
        }
    }
    batches
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::passes::shadows::clips::{Clip, Cutout};

    fn cutout(material: usize) -> CasterClip {
        CasterClip {
            clip: Clip::of(0, material),
            cutout: Some(Cutout {
                cutoff: 0.5,
                textured: true,
                vertex_colors: false,
                mapping: Default::default(),
            }),
        }
    }

    fn runs<T>(clip_of: impl Fn(usize) -> T) -> Vec<(Range<u32>, T)> {
        let slots = [(0, 0..3), (1, 3..6), (2, 6..9)];
        slots.into_iter().map(|(s, r)| (r, clip_of(s))).collect()
    }

    #[test]
    fn plain_runs_join_into_one_draw() {
        let joined = join_alike(runs(|_| None::<&CasterClip>));
        assert_eq!(joined.len(), 1);
        assert_eq!(joined[0].0, 0..9);
    }

    #[test]
    fn a_cutout_run_draws_apart_from_its_plain_neighbours() {
        let leaf = cutout(4);
        let runs = join_alike(runs(|slot| (slot == 1).then_some(&leaf)));
        let shape: Vec<_> = runs.iter().map(|(r, c)| (r.clone(), c.is_some())).collect();
        assert_eq!(shape, vec![(0..3, false), (3..6, true), (6..9, false)]);
    }

    #[test]
    fn differently_joined_runs_of_one_mesh_never_share_a_draw() {
        use super::super::{batch_casters, CasterData, CasterKey};
        use crate::gpu::pipelines::winding::Facing;
        use crate::scene::MeshHandle;
        let leaf = cutout(4);
        let a = join_alike([(0..3, None), (3..6, None)]);
        let b = join_alike([(0..3, None), (3..6, Some(&leaf))]);
        let casters = a
            .into_iter()
            .chain(b)
            .map(|(indices, clip)| {
                let key = CasterKey {
                    facing: Facing::Ccw,
                    clip: clip.map(|c| c.clip),
                    mesh: MeshHandle(0),
                    indices: indices.into(),
                };
                (key, CasterData::new(glam::Mat4::IDENTITY, [0; 2]))
            })
            .collect::<Vec<_>>();
        let casters = casters.iter().map(|(k, c)| (k, c)).collect();
        let batches = batch_casters(casters, true, &mut Vec::new());
        let drawn: Vec<_> = batches
            .iter()
            .map(|b| (b.key.clip.is_some(), b.key.indices.range(), b.counts().1))
            .collect();
        assert_eq!(drawn, [(false, 0..3, 1), (false, 0..6, 1), (true, 3..6, 1)]);
    }
}
