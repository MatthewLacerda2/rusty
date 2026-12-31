//! Frames are counted, never timed, so a replay plans the same atlas.

use std::collections::BTreeMap;

use super::alloc::CellGrid;
use super::fit::AtlasSize;
use super::hysteresis::settle;
use super::plan::{candidates, faces, AtlasPlan, Candidate};
use super::share::{share, Claim, Share};
use super::slot::Slot;
use super::view::Frame;
use rusty_scene::SceneId;

/// Rendered frames an idle light keeps its tiles.
pub(super) const KEEP_FRAMES: u64 = 600;

#[derive(Debug, Default)]
pub(crate) struct ShadowSlots {
    pub(super) scene: Option<SceneId>,
    pub(super) frame: u64,
    pub(super) grid: CellGrid,
    pub(super) slots: BTreeMap<u32, Slot>,
}

#[derive(Clone, Copy)]
pub(super) struct Kept {
    light: usize,
    id: u32,
    faces: u32,
    pub size: u32,
    pub settled: u32,
    cramped: bool,
}

struct Want {
    light: usize,
    id: u32,
    importance: f32,
    faces: u32,
    settled: u32,
}

impl ShadowSlots {
    pub(crate) fn plan(
        &mut self,
        scene: Option<SceneId>,
        frame: &Frame,
        alive: impl Fn(u32) -> bool,
    ) -> AtlasPlan {
        if scene != self.scene || frame.size.cells() != self.grid.cells() {
            *self = Self {
                scene,
                grid: CellGrid::new(frame.size),
                ..Self::default()
            };
        }
        self.frame += 1;
        let now = self.frame;
        let gone: Vec<u32> = (self.slots.iter())
            .filter(|(&id, s)| !alive(id) || now - s.seen > KEEP_FRAMES)
            .map(|(&id, _)| id)
            .collect();
        gone.into_iter().for_each(|id| self.free(id));
        let far = (frame.lights.iter().zip(frame.ids))
            .filter(|((light, _), _)| frame.distance(light) > frame.reach.keeps);
        far.for_each(|(_, &id)| self.free(id));

        let wants: Vec<Want> = candidates(frame)
            .iter()
            .map(|c| self.want(frame, c))
            .collect();
        let (kept, dropped) = self.budget(&wants);
        self.hold(&kept, &dropped);
        self.output(frame, &kept, dropped.len() as u32)
    }

    fn hold(&mut self, kept: &[Kept], dropped: &[u32]) {
        let now = self.frame;
        for k in kept {
            match self.slots.get_mut(&k.id) {
                Some(s) if s.size == k.size && s.origins.len() as u32 == k.faces => {
                    if s.settled != k.settled {
                        s.off_band = 0;
                    }
                    s.settled = k.settled;
                    if k.cramped {
                        s.cramped = Some(now);
                    }
                }
                Some(_) => self.free(k.id),
                None => {}
            }
        }
        dropped.iter().for_each(|&id| self.free(id));
        for k in kept {
            if !self.slots.contains_key(&k.id) && !self.place_evicting(k, now) {
                self.repack(kept, now);
                break;
            }
        }
    }

    fn budget(&self, wants: &[Want]) -> (Vec<Kept>, Vec<u32>) {
        let claims: Vec<Claim> = wants.iter().map(|w| self.claim(w)).collect();
        let (mut kept, mut dropped) = (Vec::new(), Vec::new());
        for (w, given) in wants
            .iter()
            .zip(share(&claims, self.grid.cells(), self.idle_cells()))
        {
            match given {
                Some(Share { size, cramped }) => kept.push(Kept {
                    light: w.light,
                    id: w.id,
                    faces: w.faces,
                    size,
                    settled: w.settled,
                    cramped,
                }),
                None => dropped.push(w.id),
            }
        }
        (kept, dropped)
    }

    fn claim(&self, w: &Want) -> Claim {
        let slot = (self.slots.get(&w.id)).filter(|s| s.fits(w.faces));
        Claim {
            importance: w.importance,
            faces: w.faces,
            settled: w.settled,
            start: match slot {
                Some(s) if w.settled <= s.settled => s.size.min(w.settled),
                _ => w.settled,
            },
            holds_tiles: slot.is_some_and(|s| !s.evicted()),
            may_grow: slot.is_some_and(|s| s.may_grow(self.frame)),
        }
    }

    /// Settles the light's size and marks its slot seen: call once per light a frame.
    fn want(&mut self, frame: &Frame, c: &Candidate) -> Want {
        let id = frame.ids[c.light];
        let faces = faces(&frame.lights[c.light].0);
        let settled = self.settle(id, faces, c);
        if let Some(slot) = self.slots.get_mut(&id) {
            slot.seen = self.frame;
        }
        Want {
            light: c.light,
            id,
            importance: c.importance,
            faces,
            settled,
        }
    }

    fn settle(&mut self, id: u32, faces: u32, c: &Candidate) -> u32 {
        let Some(slot) = (self.slots.get_mut(&id)).filter(|s| s.fits(faces)) else {
            return c.size;
        };
        if slot.seen + 1 != self.frame {
            slot.off_band = 0;
        }
        settle(slot.settled, &mut slot.off_band, c.want, c.size)
    }

    fn idle_cells(&self) -> u32 {
        (self.slots.values())
            .filter(|s| s.seen < self.frame)
            .map(Slot::cells)
            .sum()
    }

    fn place_evicting(&mut self, k: &Kept, now: u64) -> bool {
        loop {
            if let Some(origins) = self.try_place(k.size, k.faces) {
                self.slots.insert(k.id, Slot::new(origins, k, now));
                return true;
            }
            let idle = (self.slots.iter())
                .filter(|(_, s)| s.seen < now && !s.evicted())
                .min_by_key(|(&id, s)| (s.seen, id))
                .map(|(&id, _)| id);
            match idle {
                Some(victim) => self.evict(victim),
                None => return false,
            }
        }
    }

    fn try_place(&mut self, size: u32, faces: u32) -> Option<Vec<[u32; 2]>> {
        let mut origins = Vec::with_capacity(faces as usize);
        for _ in 0..faces {
            match self.grid.place(size) {
                Some(origin) => origins.push(origin),
                None => {
                    origins.iter().for_each(|&o| self.grid.free(o, size));
                    return None;
                }
            }
        }
        Some(origins)
    }

    /// Called once idle slots are evicted: largest first in Z-order leaves no gap, so all kept fit.
    fn repack(&mut self, kept: &[Kept], now: u64) {
        let mut order: Vec<&Kept> = kept.iter().collect();
        order.sort_by_key(|k| std::cmp::Reverse(k.size));
        self.grid = self.grid.emptied();
        for k in order {
            let origins = (self.try_place(k.size, k.faces))
                .expect("the budget leaves room for every kept light, packed largest first");
            let mut s = Slot::new(origins, k, now);
            if let Some(was) = self.slots.get(&k.id) {
                s.cramped = was.cramped;
                if was.settled == k.settled {
                    s.off_band = was.off_band;
                }
            }
            self.slots.insert(k.id, s);
        }
    }

    fn output(&self, frame: &Frame, kept: &[Kept], dropped: u32) -> AtlasPlan {
        let mut out = AtlasPlan {
            dropped,
            resizing: kept.iter().any(|k| self.slots[&k.id].off_band > 0),
            ..AtlasPlan::default()
        };
        for k in kept {
            let light = &frame.lights[k.light].0;
            out.add((k.light, light), &self.slots[&k.id].origins, k.size);
        }
        out
    }

    /// Whether the tiles held are of this scene and this size of atlas.
    pub(super) fn serves(&self, scene: SceneId, size: AtlasSize) -> bool {
        self.scene == Some(scene) && size.cells() == self.grid.cells()
    }

    pub(super) fn grid_of(&self, scene: SceneId, size: AtlasSize) -> Option<CellGrid> {
        (self.serves(scene, size)).then(|| self.grid.clone())
    }

    /// The tiles a light of `faces` faces holds, in view or not, and their size.
    pub(super) fn tiles_of(&self, id: u32, faces: u32) -> Option<(&[[u32; 2]], u32)> {
        let slot = (self.slots.get(&id)).filter(|s| s.origins.len() as u32 == faces)?;
        Some((&slot.origins, slot.size))
    }

    pub(super) fn evict(&mut self, id: u32) {
        if let Some(slot) = self.slots.get_mut(&id) {
            for origin in slot.origins.drain(..) {
                self.grid.free(origin, slot.size);
            }
        }
    }

    fn free(&mut self, id: u32) {
        self.evict(id);
        self.slots.remove(&id);
    }

    #[cfg(test)]
    pub(super) fn held_cells(&self) -> (u32, u32) {
        let by_slots = self.slots.values().map(Slot::cells).sum();
        (self.grid.cells() - self.grid.free_cells(), by_slots)
    }
}

#[cfg(test)]
#[path = "slots_tests.rs"]
pub(super) mod tests;
