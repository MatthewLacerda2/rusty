//! Frames are counted, never timed, so a replay plans the same atlas.

use std::collections::BTreeMap;

use glam::{Mat4, Vec3};

use super::alloc::{cells, CellGrid};
use super::hysteresis::settle;
use super::plan::{candidates, faces, light_views, texel_at_one_metre, AtlasPlan, Candidate, Tile};
use super::share::{share, Claim};
use crate::clusters::LocalLight;
use rusty_scene::SceneId;

/// Rendered frames an idle light keeps its tiles.
pub(super) const KEEP_FRAMES: u64 = 600;

pub(crate) struct Frame<'a> {
    pub lights: &'a [(LocalLight, bool)],
    pub ids: &'a [u32],
    pub view_proj: Mat4,
    pub eye: Vec3,
}

#[derive(Debug)]
struct Slot {
    origins: Vec<[u32; 2]>,
    size: u32,
    /// The size the hysteresis settled on, before the budget halved it.
    settled: u32,
    seen: u64,
    off_band: u32,
}

#[derive(Debug, Default)]
pub(crate) struct ShadowSlots {
    scene: Option<SceneId>,
    frame: u64,
    grid: CellGrid,
    slots: BTreeMap<u32, Slot>,
}

#[derive(Clone, Copy)]
struct Kept {
    light: usize,
    id: u32,
    faces: u32,
    size: u32,
    settled: u32,
}

struct Want {
    light: usize,
    id: u32,
    importance: f32,
    faces: u32,
    settled: u32,
}

impl Slot {
    fn cells(&self) -> u32 {
        self.origins.len() as u32 * cells(self.size)
    }
}

impl ShadowSlots {
    pub(crate) fn plan(
        &mut self,
        scene: Option<SceneId>,
        frame: &Frame,
        alive: impl Fn(u32) -> bool,
    ) -> AtlasPlan {
        if scene != self.scene {
            *self = Self {
                scene,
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

        let wants: Vec<Want> = candidates(frame.lights, frame.view_proj, frame.eye)
            .iter()
            .map(|c| self.want(frame, c))
            .collect();
        loop {
            let idle = self.idle_cells();
            let (kept, dropped) = self.budget(&wants, idle);
            self.hold(&kept, &dropped);
            // An evicted light leaves room: hand it out now, not as a second change next frame.
            if self.idle_cells() == idle {
                return self.output(frame, &kept, dropped.len() as u32);
            }
        }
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

    fn budget(&self, wants: &[Want], idle: u32) -> (Vec<Kept>, Vec<u32>) {
        let claims: Vec<Claim> = wants.iter().map(|w| self.claim(w)).collect();
        let (mut kept, mut dropped) = (Vec::new(), Vec::new());
        for (w, size) in wants.iter().zip(share(&claims, idle)) {
            match size {
                Some(size) => kept.push(Kept {
                    light: w.light,
                    id: w.id,
                    faces: w.faces,
                    size,
                    settled: w.settled,
                }),
                None => dropped.push(w.id),
            }
        }
        (kept, dropped)
    }

    fn claim(&self, w: &Want) -> Claim {
        let slot = (self.slots.get(&w.id)).filter(|s| s.origins.len() as u32 == w.faces);
        Claim {
            importance: w.importance,
            faces: w.faces,
            settled: w.settled,
            start: match slot {
                Some(s) if w.settled <= s.settled => s.size.min(w.settled),
                _ => w.settled,
            },
            holds_tiles: slot.is_some(),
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
        let now = self.frame;
        let Some(slot) = self.slots.get_mut(&id) else {
            return c.size;
        };
        if slot.origins.len() as u32 != faces {
            return c.size;
        }
        if slot.seen + 1 != now {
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
                self.slots.insert(k.id, slot(origins, k, now));
                return true;
            }
            let idle = (self.slots.iter())
                .filter(|(_, s)| s.seen < now)
                .min_by_key(|(&id, s)| (s.seen, id))
                .map(|(&id, _)| id);
            match idle {
                Some(victim) => self.free(victim),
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
        let old = std::mem::take(&mut self.slots);
        self.grid = CellGrid::default();
        for k in order {
            let origins = (self.try_place(k.size, k.faces))
                .expect("the budget leaves room for every kept light, packed largest first");
            let off_band = (old.get(&k.id))
                .filter(|s| s.settled == k.settled)
                .map_or(0, |s| s.off_band);
            let s = Slot {
                off_band,
                ..slot(origins, k, now)
            };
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
            let (light, id, size) = (k.light, k.id, k.size);
            let slot = &self.slots[&id];
            let l = &frame.lights[light].0;
            out.shadows.push((light, out.tiles.len() as u32));
            let texel = texel_at_one_metre(l, size);
            for (view_proj, &origin) in light_views(l).into_iter().zip(&slot.origins) {
                out.tiles.push(Tile {
                    view_proj,
                    origin,
                    size,
                    texel,
                    light: Vec3::from(l.position),
                    statics: true,
                });
            }
        }
        out
    }

    fn free(&mut self, id: u32) {
        if let Some(slot) = self.slots.remove(&id) {
            for origin in slot.origins {
                self.grid.free(origin, slot.size);
            }
        }
    }

    #[cfg(test)]
    pub(super) fn held_cells(&self) -> (u32, u32) {
        let by_slots = self.slots.values().map(Slot::cells).sum();
        (super::alloc::ATLAS_CELLS - self.grid.free_cells(), by_slots)
    }
}

fn slot(origins: Vec<[u32; 2]>, k: &Kept, now: u64) -> Slot {
    Slot {
        origins,
        size: k.size,
        settled: k.settled,
        seen: now,
        off_band: 0,
    }
}

#[cfg(test)]
#[path = "slots_tests.rs"]
mod tests;
