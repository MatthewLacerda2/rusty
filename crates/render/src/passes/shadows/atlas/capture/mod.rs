//! A realtime probe's shadows: the player's tiles, and free room its plan never sees taken. Later
//! captures find that room kept until the player uses it or another lamp needs it, the longest
//! unused first.

use std::collections::BTreeMap;

use super::alloc::CellGrid;
use super::fit::AtlasSize;
use super::plan::{candidates, faces, ranked, AtlasPlan, MIN_TILE};
use super::slots::ShadowSlots;
use super::view::Frame;
use crate::clusters::LocalLight;
use rusty_core::settings::quality::ShadowQuality;
use rusty_scene::{Scene, SceneId};

#[derive(Clone, Copy)]
pub(crate) struct Held<'a> {
    pub slots: &'a ShadowSlots,
    pub scene: SceneId,
    pub size: AtlasSize,
}

#[derive(Clone, Copy)]
pub(crate) struct Around<'a> {
    pub lights: &'a [(LocalLight, bool)],
    /// Metres from the probe to the farthest point a face shows.
    pub far: f32,
}

/// Kept for all six faces: no seam.
#[derive(Clone, Copy, Debug)]
enum Choice {
    Unshadowed {
        faces: u32,
    },
    Shadowed {
        faces: u32,
        /// A face shows its shadow.
        drawn: bool,
    },
}

/// One cell per face.
#[derive(Debug)]
struct Room {
    origins: Vec<[u32; 2]>,
    last_used: u64,
}

#[derive(Debug, Default)]
pub(crate) struct CaptureTiles {
    begun: Option<(ShadowQuality, AtlasSize)>,
    captures: u64,
    lamps: BTreeMap<u32, Choice>,
    torn: bool,
    rooms: BTreeMap<u32, Room>,
}

impl Choice {
    fn shadowed(faces: u32) -> Self {
        let drawn = false;
        Self::Shadowed { faces, drawn }
    }
}

impl<'a> Held<'a> {
    pub(crate) fn of(slots: &'a ShadowSlots, scene: &Scene, size: AtlasSize) -> Self {
        let scene = scene.id();
        Self { slots, scene, size }
    }

    fn room(&self) -> CellGrid {
        (self.slots.grid_of(self.scene, self.size)).unwrap_or_else(|| CellGrid::new(self.size))
    }

    fn tiles(&self, id: u32, faces: u32) -> (&[[u32; 2]], u32) {
        let slots = self.slots;
        let found = (slots.serves(self.scene, self.size)).then(|| slots.tiles_of(id, faces));
        found.flatten().unwrap_or((&[], MIN_TILE))
    }

    fn holds(&self, id: u32, faces: u32) -> bool {
        !self.tiles(id, faces).0.is_empty()
    }
}

impl CaptureTiles {
    pub(crate) fn begin(&mut self, quality: ShadowQuality, size: AtlasSize) {
        self.begun = Some((quality, size));
        self.captures += 1;
        self.lamps.clear();
        self.torn = false;
    }

    /// `(lamp, faces)`.
    pub(super) fn asked(&self) -> impl Iterator<Item = (u32, u32)> + '_ {
        (self.lamps.iter()).map(|(&id, choice)| match *choice {
            Choice::Unshadowed { faces } | Choice::Shadowed { faces, .. } => (id, faces),
        })
    }

    /// Whether the capture must start over: the player took a drawn lamp's room (it
    /// stays unshadowed, so this ends), or the preset or atlas changed.
    pub(crate) fn tore(
        &mut self,
        held: Held,
        quality: ShadowQuality,
        alive: impl Fn(u32) -> bool,
    ) -> bool {
        if self.begun != Some((quality, held.size)) {
            self.begin(quality, held.size);
            return true;
        }
        self.settle(held, alive);
        let torn = std::mem::take(&mut self.torn);
        if torn {
            for choice in self.lamps.values_mut() {
                if let Choice::Shadowed { drawn, .. } = choice {
                    *drawn = false;
                }
            }
        }
        torn
    }

    pub(crate) fn plan(
        &mut self,
        held: Held,
        frame: &Frame,
        around: Around,
        alive: impl Fn(u32) -> bool,
    ) -> AtlasPlan {
        for ((light, _), id) in frame.lights.iter().zip(frame.ids) {
            if let Some(Choice::Shadowed { faces: was, .. }) = self.lamps.get_mut(id) {
                *was = faces(light);
            }
        }
        let mut grid = self.settle(held, alive);
        self.choose(held, frame, around, &mut grid);

        let mut out = AtlasPlan::default();
        for c in candidates(frame) {
            let (id, light) = (frame.ids[c.light], &frame.lights[c.light].0);
            let Some(Choice::Shadowed { faces, drawn }) = self.lamps.get_mut(&id) else {
                out.dropped += 1;
                continue;
            };
            *drawn = true;
            let (origins, size) = match held.tiles(id, *faces) {
                ([], _) => {
                    let room = (self.rooms.get_mut(&id)).expect("`settle` or `choose` gave it");
                    room.last_used = self.captures;
                    (room.origins.as_slice(), MIN_TILE)
                }
                players => players,
            };
            out.add((c.light, light), origins, size);
        }
        out
    }

    fn settle(&mut self, held: Held, alive: impl Fn(u32) -> bool) -> CellGrid {
        self.lamps.retain(|&id, _| alive(id));
        let mut grid = held.room();
        self.rooms.retain(|&id, room| {
            let free = |&o: &[u32; 2]| grid.is_free(o, MIN_TILE);
            let stays = alive(id) && room.origins.iter().all(free);
            if stays {
                room.origins.iter().for_each(|&o| grid.take(o, MIN_TILE));
            }
            stays
        });
        for id in self.lamps.keys().copied().collect::<Vec<_>>() {
            let Choice::Shadowed { faces, drawn } = self.lamps[&id] else {
                continue;
            };
            if !held.holds(id, faces) && !self.give_room(held, (id, faces), &mut grid) {
                self.torn |= drawn;
                self.lamps.insert(id, Choice::Unshadowed { faces });
            }
        }
        grid
    }

    fn give_room(&mut self, held: Held, (id, faces): (u32, u32), grid: &mut CellGrid) -> bool {
        if self.uses_room(held, id) {
            return true;
        }
        self.free(id, grid);
        let mut idle: Vec<(u64, u32)> = (self.idle(held))
            .map(|(id, room)| (room.last_used, id))
            .collect();
        idle.sort();
        if self.spare(held, grid) < faces {
            return false;
        }
        let mut idle = idle.into_iter();
        let origins = loop {
            if let Some(origins) = grid.place_last(MIN_TILE, faces) {
                break origins;
            }
            let (_, oldest) = idle.next().expect("the idle rooms hold what is missing");
            self.free(oldest, grid);
        };
        let last_used = self.captures;
        self.rooms.insert(id, Room { origins, last_used });
        true
    }

    fn uses_room(&self, held: Held, id: u32) -> bool {
        let Some(&Choice::Shadowed { faces, .. }) = self.lamps.get(&id) else {
            return false;
        };
        let fits = |room: &Room| room.origins.len() as u32 == faces;
        !held.holds(id, faces) && self.rooms.get(&id).is_some_and(fits)
    }

    fn idle<'a>(&'a self, held: Held<'a>) -> impl Iterator<Item = (u32, &'a Room)> {
        (self.rooms.iter())
            .filter(move |(&id, _)| !self.uses_room(held, id))
            .map(|(&id, room)| (id, room))
    }

    fn spare(&self, held: Held, grid: &CellGrid) -> u32 {
        let idle = self.idle(held).map(|(_, room)| room.origins.len() as u32);
        grid.free_cells() + idle.sum::<u32>()
    }

    fn free(&mut self, id: u32, grid: &mut CellGrid) {
        for origin in self.rooms.remove(&id).into_iter().flat_map(|r| r.origins) {
            grid.free(origin, MIN_TILE);
        }
    }

    fn choose(&mut self, held: Held, frame: &Frame, around: Around, grid: &mut CellGrid) {
        let frame = Frame {
            lights: around.lights,
            ..*frame
        };
        let seen = |l: &LocalLight| frame.distance(l) < around.far + l.range;
        // Given once all are chosen, so none evicts a later one's.
        let mut left = self.spare(held, grid);
        let mut chosen = Vec::new();
        for c in ranked(&frame, seen) {
            let (id, faces) = (frame.ids[c.light], faces(&frame.lights[c.light].0));
            if self.lamps.contains_key(&id) {
                continue;
            }
            let choice = if held.holds(id, faces) {
                Choice::shadowed(faces)
            } else if faces <= left {
                left -= faces;
                chosen.push((id, faces));
                Choice::shadowed(faces)
            } else {
                Choice::Unshadowed { faces }
            };
            self.lamps.insert(id, choice);
        }
        for lamp in chosen {
            let given = self.give_room(held, lamp, grid);
            debug_assert!(given, "`left` counted its room");
        }
    }
}

#[cfg(test)]
mod tests;
