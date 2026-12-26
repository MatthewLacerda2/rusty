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
    /// The last [`Self::note`]'s frame: those since drew what it did.
    noted: u64,
    /// When the next size not drawn since goes.
    expires: u64,
    /// The sizes no later one reached, largest first.
    seen: BTreeMap<String, VecDeque<Drawn>>,
}

impl Sights {
    pub(super) fn note(&mut self, drawn: BTreeMap<String, f32>) {
        self.catch_up();
        self.frame += 1;
        self.noted = self.frame;
        for (map, pixels) in drawn {
            let sizes = self.seen.entry(map).or_default();
            while sizes.pop_back_if(|s| s.pixels <= pixels).is_some() {}
            sizes.push_back(Drawn {
                pixels,
                frame: self.frame,
            });
        }
        self.let_go();
    }

    /// A frame that drew what the last did; whether an old size went.
    pub(super) fn repeat(&mut self) -> bool {
        self.frame += 1;
        if self.frame < self.expires {
            return false;
        }
        self.catch_up();
        self.let_go();
        true
    }

    fn catch_up(&mut self) {
        let lasts = self.seen.values_mut().filter_map(|sizes| sizes.back_mut());
        for last in lasts.filter(|s| s.frame == self.noted) {
            last.frame = self.frame;
        }
        self.noted = self.frame;
    }

    fn let_go(&mut self) {
        let now = self.frame;
        self.expires = u64::MAX;
        self.seen.retain(|_, sizes| {
            while sizes.pop_front_if(|s| now - s.frame >= HOLD).is_some() {}
            let oldest = sizes.front().filter(|s| s.frame != now);
            self.expires = oldest.map_or(self.expires, |s| self.expires.min(s.frame + HOLD));
            !sizes.is_empty()
        });
    }

    /// Its largest use lately, and whether it was drawn this frame.
    pub(super) fn of(&self, map: &str) -> Option<(f32, bool)> {
        let sizes = self.seen.get(map)?;
        let (largest, last) = (sizes.front()?, sizes.back()?);
        Some((largest.pixels, last.frame == self.noted))
    }
}
