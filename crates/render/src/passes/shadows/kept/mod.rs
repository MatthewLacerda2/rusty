//! Statics that cast what the camera sees of them are kept in the sun's static layers. When one
//! changes, its patch of each layer is drawn again that same frame, so no shadow is late or
//! doubled. One in a cross-fade casts each frame until the fade ends.

mod patch;

use glam::Vec3;

pub(super) use patch::{patches, Patch};

use super::casters::CasterFrame;
use super::StaticsKey;
use crate::gpu::ops::{remade, KeptList};
use crate::lod::{max_scale, LodSelection};
use crate::scene::{Casts, RenderObject};
use crate::{SmallLimits, SmallObjectCull};
use rusty_core::collections::Map;

/// Past it every layer is drawn again whole.
const MAX_BOXES: usize = 256;

type Bounds = Option<(Vec3, Vec3)>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Held {
    /// Hidden, too small or casting nothing.
    No,
    /// In the static layers.
    Kept,
    /// Drawn each frame: in a cross-fade, or moved by its shader.
    EachFrame,
}

/// Copied from its object at each touch.
struct Caster {
    id: u32,
    held: Held,
    casts: Option<Casts>,
    bounds: Bounds,
    limits: SmallLimits,
    /// Its longest side in the world.
    size: f32,
}

impl Caster {
    fn of(frame: &CasterFrame, id: u32) -> Self {
        let object = frame.objects.object(id);
        let size = |o: &RenderObject| {
            let (min, max) = o.local_aabb;
            (max - min).max_element() * max_scale(o.world)
        };
        Self {
            id,
            held: Held::No,
            casts: object
                .filter(|o| o.throws_shadow())
                .map(|o| frame.objects.casts(id, o))
                .filter(|&casts| casts != Casts::Baked),
            bounds: object.and_then(|o| o.bounds),
            limits: object.map_or_else(SmallLimits::default, |o| o.small),
            size: object.map_or(0.0, size),
        }
    }

    fn pick(&mut self, small: &SmallObjectCull, lod: &LodSelection) {
        let culled = || {
            let centre = self.bounds.map(|(lo, hi)| (lo + hi) * 0.5);
            centre.is_some_and(|c| small.culls_sized(self.limits, c, || self.size))
        };
        self.held = match self.casts {
            None => Held::No,
            Some(_) if lod.hides(self.id) => Held::No,
            Some(casts) if casts != Casts::ByView || lod.fade(self.id) != 0 => Held::EachFrame,
            Some(_) if culled() => Held::No,
            Some(_) => Held::Kept,
        };
    }
}

#[derive(Debug, PartialEq)]
pub(super) enum Changed {
    All,
    Boxes(Vec<(Vec3, Vec3)>),
}

impl Changed {
    fn add(&mut self, bounds: Bounds) {
        let bounds = bounds.filter(|(lo, hi)| lo.is_finite() && hi.is_finite());
        match (bounds, &mut *self) {
            (Some(b), Self::Boxes(boxes)) if boxes.len() < MAX_BOXES => boxes.push(b),
            _ => *self = Self::All,
        }
    }

    pub(super) fn nothing(&self) -> bool {
        matches!(self, Self::Boxes(boxes) if boxes.is_empty())
    }
}

#[derive(Clone, Copy, PartialEq)]
struct Seen {
    statics: StaticsKey,
    build: u64,
    touches: u64,
    lod: u64,
    small: SmallObjectCull,
}

#[derive(Default)]
pub(super) struct KeptCasters {
    seen: Option<Seen>,
    casters: Vec<Caster>,
    at: Map<u32, u32>,
    each_frame: Vec<u32>,
}

impl KeptCasters {
    pub(super) fn each_frame(&self) -> &[u32] {
        &self.each_frame
    }

    /// Where the static layers must be drawn again this frame.
    pub(super) fn follow(&mut self, frame: &CasterFrame, lod: &LodSelection) -> Changed {
        let (build, touches) = frame.objects.caster_changes();
        let now = Seen {
            statics: frame.statics,
            build,
            touches,
            lod: lod.stamp(),
            small: frame.small,
        };
        let was = self.seen.replace(now);
        if was == Some(now) {
            return Changed::Boxes(Vec::new());
        }
        remade(KeptList::KeptCasters);
        let same = was.filter(|w| (w.statics, w.build) == (now.statics, now.build));
        let mut changed = match same {
            Some(was) => self.touch(frame, lod, was.touches),
            None => {
                self.list(frame);
                Changed::All
            }
        };
        let picked = same.is_none_or(|w| (w.lod, w.small) != (now.lod, now.small));
        if picked && !self.casters.is_empty() {
            self.pick(&frame.small, lod, &mut changed);
        }
        self.each_frame.clear();
        let each_frame = self.casters.iter().filter(|c| c.held == Held::EachFrame);
        self.each_frame.extend(each_frame.map(|c| c.id));
        changed
    }

    fn list(&mut self, frame: &CasterFrame) {
        let index = frame.objects.caster_index();
        let ids = index.by_view().iter().chain(index.each_frame());
        self.casters = ids.map(|&id| Caster::of(frame, id)).collect();
        self.at = self.casters.iter().map(|c| c.id).zip(0..).collect();
    }

    fn touch(&mut self, frame: &CasterFrame, lod: &LodSelection, since: u64) -> Changed {
        let mut changed = Changed::Boxes(Vec::new());
        for id in frame.objects.touched_since(since) {
            let mut now = Caster::of(frame, id);
            now.pick(&frame.small, lod);
            if now.held == Held::Kept {
                changed.add(now.bounds);
            }
            match self.at.get(&id) {
                Some(&at) => {
                    let was = std::mem::replace(&mut self.casters[at as usize], now);
                    if was.held == Held::Kept {
                        changed.add(was.bounds);
                    }
                }
                None if now.casts.is_some() => {
                    self.at.insert(id, self.casters.len() as u32);
                    self.casters.push(now);
                }
                None => {}
            }
        }
        changed
    }

    fn pick(&mut self, small: &SmallObjectCull, lod: &LodSelection, changed: &mut Changed) {
        for caster in &mut self.casters {
            let was = caster.held;
            caster.pick(small, lod);
            if (was == Held::Kept) != (caster.held == Held::Kept) {
                changed.add(caster.bounds);
            }
        }
    }
}

#[cfg(test)]
mod copies_gpu_tests;
#[cfg(test)]
mod events_gpu_tests;
#[cfg(test)]
mod look;
#[cfg(test)]
mod replaced_gpu_tests;
#[cfg(test)]
mod turning_gpu_tests;
#[cfg(test)]
mod walk_gpu_tests;
#[cfg(test)]
mod wood;
