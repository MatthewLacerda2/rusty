use glam::{Quat, Vec3};

use super::volume::{rotate, ProbeFrame};

/// Per axis.
const SLABS: usize = 64;

/// Per metre from the origin: what `rotate`'s turn back and `to_frame` can disagree by.
const TURN_SLACK: f32 = 1e-3;

/// Which probes may reach a point: the world split into slabs along X and along Z, each naming
/// the probes whose reach touches it. It may name one that falls short, never miss one.
#[derive(Clone, Debug, Default)]
pub(super) struct Slabs {
    x: Axis,
    z: Axis,
    /// Per slab, a bit a probe.
    words: usize,
}

#[derive(Clone, Debug, Default)]
struct Axis {
    start: f32,
    per_metre: f32,
    bits: Vec<u64>,
}

impl Axis {
    fn new(ranges: &[Option<(f32, f32)>], words: usize) -> Self {
        let known = ranges.iter().flatten();
        let (start, end) = known.fold((f32::MAX, f32::MIN), |(lo, hi), r| {
            (lo.min(r.0), hi.max(r.1))
        });
        let per_metre = SLABS as f32 / (end - start);
        let mut axis = Self {
            start,
            per_metre: if per_metre.is_finite() {
                per_metre
            } else {
                0.0
            },
            bits: vec![0; SLABS * words],
        };
        for (probe, range) in ranges.iter().enumerate() {
            let slabs = match range {
                Some((lo, hi)) => axis.slab(*lo)..=axis.slab(*hi),
                None => 0..=SLABS - 1,
            };
            for slab in slabs {
                axis.bits[slab * words + probe / 64] |= 1 << (probe % 64);
            }
        }
        axis
    }

    /// Never falls as `at` rises, so a range's ends bound the slabs of what lies between.
    fn slab(&self, at: f32) -> usize {
        (((at - self.start) * self.per_metre) as usize).min(SLABS - 1)
    }

    fn at(&self, at: f32, words: usize) -> &[u64] {
        &self.bits[self.slab(at) * words..][..words]
    }
}

impl Slabs {
    /// Each probe's frame, and its reach there (`None`: everywhere).
    pub(super) fn new(frames: &[(ProbeFrame, Option<(Vec3, Vec3)>)]) -> Self {
        let words = frames.len().div_ceil(64);
        if words == 0 {
            return Self::default();
        }
        let worlds: Vec<_> = frames.iter().map(|(f, reach)| world(f, *reach)).collect();
        let along = |axis: fn(Vec3) -> f32| -> Vec<_> {
            (worlds.iter())
                .map(|w| w.map(|(lo, hi)| (axis(lo), axis(hi))))
                .collect()
        };
        Self {
            x: Axis::new(&along(|v| v.x), words),
            z: Axis::new(&along(|v| v.z), words),
            words,
        }
    }

    /// In index order.
    pub(super) fn near(&self, point: Vec3) -> impl Iterator<Item = usize> + '_ {
        let (x, z) = match self.words {
            0 => (&[][..], &[][..]),
            words => (self.x.at(point.x, words), self.z.at(point.z, words)),
        };
        x.iter().zip(z).enumerate().flat_map(|(word, (x, z))| {
            let mut left = x & z;
            std::iter::from_fn(move || {
                let bit = (left != 0).then(|| left.trailing_zeros() as usize)?;
                left &= left - 1;
                Some(64 * word + bit)
            })
        })
    }
}

fn world(frame: &ProbeFrame, reach: Option<(Vec3, Vec3)>) -> Option<(Vec3, Vec3)> {
    let (lo, hi) = reach?;
    if frame.inverse == Quat::IDENTITY {
        return Some((lo, hi));
    }
    // A turn and its undoing differ by up to four times this.
    let off = (frame.inverse.length_squared() - 1.0).abs();
    if off.is_nan() || off > TURN_SLACK / 4.0 {
        return None;
    }
    let back = frame.inverse.conjugate();
    let (mut min, mut max) = (Vec3::MAX, Vec3::MIN);
    for corner in 0..8 {
        let pick = |bit: usize, lo: f32, hi: f32| if corner & bit == 0 { lo } else { hi };
        let local = Vec3::new(
            pick(1, lo.x, hi.x),
            pick(2, lo.y, hi.y),
            pick(4, lo.z, hi.z),
        );
        let at = rotate(back, local);
        let slack = TURN_SLACK * (1.0 + local.length());
        (min, max) = (min.min(at - slack), max.max(at + slack));
    }
    (min.is_finite() && max.is_finite()).then_some((min, max))
}
