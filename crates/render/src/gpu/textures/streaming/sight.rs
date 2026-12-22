//! How large each texture was lately drawn, so a glance away is not a need gone.

use std::collections::BTreeMap;

/// Main frames a texture's largest use stands for after it was drawn that large: about two
/// seconds at 60 fps, longer than a look over the shoulder.
pub(super) const HOLD: u64 = 120;

struct Sight {
    /// The largest of the last [`HOLD`] frames, in pixels.
    pixels: f32,
    peak: u64,
    last: u64,
}

#[derive(Default)]
pub(super) struct Sights {
    frame: u64,
    seen: BTreeMap<String, Sight>,
}

impl Sights {
    pub(super) fn note(&mut self, drawn: BTreeMap<String, f32>) {
        self.frame += 1;
        let now = self.frame;
        for (map, pixels) in drawn {
            let sight = self.seen.entry(map).or_insert(Sight {
                pixels,
                peak: now,
                last: now,
            });
            sight.last = now;
            if pixels >= sight.pixels || now - sight.peak >= HOLD {
                (sight.pixels, sight.peak) = (pixels, now);
            }
        }
        self.seen.retain(|_, s| now - s.last < HOLD);
    }

    /// Its largest use lately, and whether it was drawn this frame.
    pub(super) fn of(&self, map: &str) -> Option<(f32, bool)> {
        let sight = self.seen.get(map)?;
        Some((sight.pixels, sight.last == self.frame))
    }
}
