/// Samples per texel, split by whether the view sees the texel's batch first
/// ([`BakeTexels::seen`](super::BakeTexels::seen)); both alike without a view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassSamples {
    pub seen: u32,
    pub rest: u32,
}

impl PassSamples {
    pub fn of(&self, seen: bool) -> u32 {
        if seen {
            self.seen
        } else {
            self.rest
        }
    }
}

pub(in crate::lightmap) fn steps(samples: u32, per_pass: u32, split: bool) -> Vec<PassSamples> {
    let per_pass = per_pass.max(1);
    let mut counts = Vec::new();
    let mut done = 0;
    while done < samples.max(1) {
        let count = per_pass.min(samples.max(1) - done);
        counts.push(count);
        done += count;
    }
    let both = |&c: &u32| PassSamples { seen: c, rest: c };
    if !split || counts.len() < 2 {
        return counts.iter().map(both).collect();
    }
    let later = &counts[1..];
    let view = later.iter().map(|&c| PassSamples { seen: c, rest: 0 });
    let rest = later.iter().map(|&c| PassSamples { seen: 0, rest: c });
    std::iter::once(both(&counts[0]))
        .chain(view)
        .chain(rest)
        .collect()
}
