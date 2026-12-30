//! What the reflection probe ceiling leaves out.

use glam::Vec3;

use super::level::Level;
use super::split::Fitted;
use super::ReflectionPlan;
use crate::placement::rank::Rank;

/// `count` wanted, cut to `max`: splits join, then the lowest in rank and size go.
pub(super) fn cut(
    level: &Level,
    (mut fitted, open): (Vec<Fitted>, Option<ReflectionPlan>),
    (ranks, ranked): (&[Rank], bool),
    (max, count): (usize, usize),
    free: impl Fn(&ReflectionPlan) -> bool,
) -> Vec<ReflectionPlan> {
    let spaces = fitted.len() + usize::from(open.is_some());
    join(&mut fitted, count - max, ranks, free);
    let mut plans: Vec<Wanted> = (fitted.into_iter())
        .flat_map(|f| {
            let (space, rank) = (Some(f.space), ranks[f.space]);
            let of = move |plan| Wanted { space, rank, plan };
            f.parts.into_iter().map(of)
        })
        .collect();
    // The open air ranks as the best of its spaces.
    let outdoors = (0..ranks.len())
        .filter(|&s| level.spaces.spaces[s].open && level.ours(s))
        .map(|s| ranks[s])
        .max();
    plans.extend(open.map(|plan| Wanted {
        space: None,
        rank: outdoors.unwrap_or(Rank::Other),
        plan,
    }));
    let left = keep(&mut plans, max);
    let said = line((spaces, count, max), (&plans, &left), ranked);
    log::warn!("[Lighting] {said}");
    plans.into_iter().map(|w| w.plan).collect()
}

/// The open air's box is of no space.
pub(super) struct Wanted {
    pub space: Option<usize>,
    pub rank: Rank,
    pub plan: ReflectionPlan,
}

/// Lowest rank first, then the least lost.
pub(super) fn join(
    fitted: &mut [Fitted],
    over: usize,
    ranks: &[Rank],
    free: impl Fn(&ReflectionPlan) -> bool,
) {
    let mut split: Vec<usize> = (0..fitted.len())
        .filter(|&k| fitted[k].parts.len() > 1 && free(&fitted[k].whole))
        .collect();
    let of = |k: usize| (ranks[fitted[k].space], fitted[k].gain);
    split.sort_by(|&a, &b| {
        let ((ra, ga), (rb, gb)) = (of(a), of(b));
        ra.cmp(&rb).then(ga.total_cmp(&gb)).then(a.cmp(&b))
    });
    let mut left = over;
    for k in split {
        if left == 0 {
            break;
        }
        left = left.saturating_sub(fitted[k].parts.len() - 1);
        fitted[k].parts = vec![fitted[k].whole];
    }
}

/// Gives back what is left out; the kept stay in order.
fn keep(wanted: &mut Vec<Wanted>, max: usize) -> Vec<Wanted> {
    let mut order: Vec<usize> = (0..wanted.len()).collect();
    let of = |k: usize| (wanted[k].rank, wanted[k].plan.volume());
    order.sort_by(|&a, &b| {
        let ((ra, va), (rb, vb)) = (of(a), of(b));
        rb.cmp(&ra).then(vb.total_cmp(&va)).then(a.cmp(&b))
    });
    let mut kept = vec![false; wanted.len()];
    order.into_iter().take(max).for_each(|k| kept[k] = true);
    let (kept, left): (Vec<_>, Vec<_>) = (wanted.drain(..).zip(kept)).partition(|w| w.1);
    wanted.extend(kept.into_iter().map(|w| w.0));
    left.into_iter().map(|w| w.0).collect()
}

/// The console's line.
pub(super) fn line(
    (spaces, count, max): (usize, usize, usize),
    (placed, left): (&[Wanted], &[Wanted]),
    ranked: bool,
) -> String {
    let mut out = format!(
        "the level's {spaces} spaces want {count} reflection probes, past the \
         {max}-probe ceiling; placed {}, left out {}",
        placed.len(),
        count.saturating_sub(placed.len())
    );
    let bare: Vec<&Wanted> = (left.iter().enumerate())
        .filter(|(i, w)| {
            let same = |o: &Wanted| o.space == w.space;
            !placed.iter().any(same) && !left[..*i].iter().any(same)
        })
        .map(|(_, w)| w)
        .collect();
    let Some(largest) = (bare.iter()).max_by(|a, b| a.plan.volume().total_cmp(&b.plan.volume()))
    else {
        out.push_str(", no space without one");
        return out;
    };
    let of = |rank: Rank| bare.iter().filter(|w| w.rank == rank).count();
    let ranks = match ranked {
        true => format!(
            "{} reached, {} seen, {} other",
            of(Rank::Reached),
            of(Rank::Seen),
            of(Rank::Other)
        ),
        false => "all of one rank".to_string(),
    };
    let at: Vec3 = largest.plan.middle();
    out.push_str(&format!(
        "; spaces with none: {} ({ranks}), the largest about ({:.1}, {:.1}, {:.1})",
        bare.len(),
        at.x,
        at.y,
        at.z
    ));
    out
}
