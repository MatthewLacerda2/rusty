use super::air::STEPS;
use super::cut::Basin;
use super::ratio;
use rusty_core::collections::Map;

/// Of a cube as large as the part, how much of a face must open for two to be one: both as
/// wide, under a beam, and one narrower, where a street's end is less.
const HALF: f32 = 0.5;
const MOST: f32 = 0.75;
const WHOLE: f32 = 1.25;
/// Of the width.
const LITTLE: f32 = 0.6;
/// Widths deep.
const SHALLOW: f32 = 0.5;
const NOOK: f32 = 2.0;
/// Cells a cut may strand in another space.
const CRUMB: f32 = 64.0;
/// Parts of a cell's face.
pub(super) const FACE: f32 = 1024.0;

#[derive(Default)]
pub(super) struct Part {
    pub cells: u64,
    widest: u16,
    pub open: bool,
    of: u32,
    pub shares: Map<u32, Share>,
    pub area: u64,
}

#[derive(Clone, Copy, Default)]
pub(super) struct Share {
    pub area: u64,
    pub widest: u16,
}

impl Share {
    pub fn add(&mut self, more: Share) {
        self.area += more.area;
        self.widest = self.widest.max(more.widest);
    }
}

impl Part {
    pub fn of(basin: &Basin) -> Self {
        Self {
            widest: basin.widest,
            open: basin.open,
            of: basin.of,
            ..Self::default()
        }
    }

    pub fn holds(&mut self, clearance: u16, open: bool) {
        self.widest = self.widest.max(clearance);
        self.open |= open;
    }

    fn cells(&self) -> f32 {
        self.cells as f32
    }

    pub fn across(&self) -> f32 {
        f32::from(self.widest) / STEPS * 2.0
    }

    /// How deep it is behind its openings, over how wide it is.
    pub fn depth(&self) -> f32 {
        self.cells() * FACE / self.area.max(1) as f32 / self.across()
    }

    pub fn opens(&mut self, to: u32, by: Share) {
        self.shares.entry(to).or_default().add(by);
        self.area += by.area;
    }

    pub fn shut(&mut self, to: u32) {
        self.area -= self.shares.remove(&to).map_or(0, |s| s.area);
    }
}

/// The neighbour a part is only the edge of, as the air over a crate or in a doorway is.
pub(super) fn home(parts: &[Part], k: u32) -> Option<u32> {
    let own = &parts[k as usize];
    let of = |n: u32| &parts[n as usize];
    let sky = |n: u32, s: Share| of(n).open && (of(n).of == own.of || s.area * 2 > own.area);
    let could = |n: u32, s: Share| {
        sky(n, s) || !of(n).open && (of(n).widest >= own.widest || own.cells() < CRUMB)
    };
    if own.open || !own.shares.iter().any(|(&n, &s)| could(n, s)) {
        return None;
    }
    // The one it opens to most first.
    let mut near: Vec<(u32, Share)> = own.shares.iter().map(|(&n, &s)| (n, s)).collect();
    near.sort_unstable_by_key(|n| (std::cmp::Reverse(n.1.area), n.0));
    let depth = own.depth();
    if let Some(&(sky, _)) = near.iter().find(|n| sky(n.0, n.1)) {
        return (depth < SHALLOW || of(sky).of == own.of).then_some(sky);
    }
    let within = |n: &&(u32, Share)| !of(n.0).open && of(n.0).of == own.of;
    if !near.iter().any(|n| within(&n)) {
        let around = near.iter().find(|n| !of(n.0).open)?;
        return (own.cells() < CRUMB).then_some(around.0);
    }
    let mut wider = (near.iter()).filter(|n| within(n) && of(n.0).widest >= own.widest);
    let as_wide = |n: &(u32, Share)| !ratio(n.1.widest, own.widest);
    let little = |a: u16, b: u16| f32::from(a) >= f32::from(b) * LITTLE;
    let face = own.cells().powf(2.0 / 3.0) * FACE;
    let alike = |n: &&(u32, Share)| {
        let much = match (ratio(own.widest, of(n.0).widest), as_wide(n)) {
            (false, true) => HALF,
            (false, false) if little(n.1.widest, own.widest) => MOST,
            (true, true) if little(own.widest, of(n.0).widest) => WHOLE,
            _ => return false,
        };
        n.1.area as f32 > face * much
    };
    if let Some(&(half, _)) = wider.clone().find(alike) {
        return Some(half);
    }
    let &(into, _) = wider.next()?;
    let mut ways = (near.iter()).filter(|n| as_wide(n) && of(n.0).cells >= own.cells);
    let one_way = ways.next().is_some_and(|n| n.0 == into) && ways.next().is_none();
    let (to, four) = (of(into), own.cells() * 4.0);
    let small = four < to.across().powi(3)
        || four < to.cells() && own.widest * 2 >= to.widest && depth < NOOK;
    (depth < SHALLOW || one_way && small).then_some(into)
}
