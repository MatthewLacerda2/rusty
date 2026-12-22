//! How large each texture was lately drawn, so a glance away is not a need gone.

use std::collections::{BTreeMap, VecDeque};

/// Main frames a texture's largest use stands for after it was drawn that large: about two
/// seconds at 60 fps, longer than a look over the shoulder.
pub(super) const HOLD: u64 = 120;

/// One drawn size and its frame.
struct Drawn {
    pixels: f32,
    frame: u64,
}

#[derive(Default)]
pub(super) struct Sights {
    frame: u64,
    /// Of the last [`HOLD`] frames, the sizes no later one reached: largest first, the last
    /// drawn at the back.
    seen: BTreeMap<String, VecDeque<Drawn>>,
}

impl Sights {
    pub(super) fn note(&mut self, drawn: BTreeMap<String, f32>) {
        self.frame += 1;
        let now = self.frame;
        for (map, pixels) in drawn {
            let sizes = self.seen.entry(map).or_default();
            while sizes.pop_back_if(|s| s.pixels <= pixels).is_some() {}
            sizes.push_back(Drawn { pixels, frame: now });
        }
        self.seen.retain(|_, sizes| {
            while sizes.pop_front_if(|s| now - s.frame >= HOLD).is_some() {}
            !sizes.is_empty()
        });
    }

    /// Its largest use lately, and whether it was drawn this frame.
    pub(super) fn of(&self, map: &str) -> Option<(f32, bool)> {
        let sizes = self.seen.get(map)?;
        let (largest, last) = (sizes.front()?, sizes.back()?);
        Some((largest.pixels, last.frame == self.frame))
    }
}
