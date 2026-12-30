//! A realtime probe's shadows: the player's tiles as they stand, and free room its plan never sees
//! taken.

use std::collections::BTreeMap;

use super::alloc::CellGrid;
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
    pub side: u32,
}

#[derive(Clone, Copy)]
pub(crate) struct Around<'a> {
    pub lights: &'a [(LocalLight, bool)],
    /// Metres from the probe to the farthest point a face shows.
    pub far: f32,
}

/// Kept for the capture's six faces, so none shows a seam.
#[derive(Debug)]
enum Choice {
    Unshadowed,
    Shadowed {
        faces: u32,
        /// Tiles of `MIN_TILE` in free room; empty while the player's serve.
        own: Vec<[u32; 2]>,
        /// A face shows its shadow.
        drawn: bool,
    },
}

#[derive(Debug, Default)]
pub(crate) struct CaptureTiles {
    quality: Option<ShadowQuality>,
    lamps: BTreeMap<u32, Choice>,
    torn: bool,
}

impl<'a> Held<'a> {
    pub(crate) fn of(slots: &'a ShadowSlots, scene: &Scene, side: u32) -> Self {
        let scene = scene.id();
        Self { slots, scene, side }
    }

    fn room(&self) -> CellGrid {
        (self.slots.grid_of(self.scene, self.side)).unwrap_or_else(|| CellGrid::new(self.side))
    }

    fn tiles(&self, id: u32, faces: u32) -> (&[[u32; 2]], u32) {
        let slots = self.slots;
        let found = (slots.serves(self.scene, self.side)).then(|| slots.tiles_of(id, faces));
        found.flatten().unwrap_or((&[], MIN_TILE))
    }

    fn holds(&self, id: u32, faces: u32) -> bool {
        !self.tiles(id, faces).0.is_empty()
    }
}

impl CaptureTiles {
    pub(crate) fn begin(&mut self, quality: ShadowQuality) {
        *self = Self {
            quality: Some(quality),
            ..Self::default()
        };
    }

    /// Whether the capture must start over: the player took the room of a lamp its faces show
    /// shadowed, or the preset changed. The lamp then stays unshadowed, so it ends.
    pub(crate) fn tore(
        &mut self,
        held: Held,
        quality: ShadowQuality,
        alive: impl Fn(u32) -> bool,
    ) -> bool {
        if self.quality != Some(quality) {
            self.begin(quality);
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
            let now = faces(light);
            if let Some(Choice::Shadowed { faces, own, .. }) = self.lamps.get_mut(id) {
                if *faces != now {
                    (*faces, *own) = (now, Vec::new());
                }
            }
        }
        let mut room = self.settle(held, alive);
        self.choose(held, frame, around, &mut room);

        let mut out = AtlasPlan::default();
        for c in candidates(frame) {
            let (id, light) = (frame.ids[c.light], &frame.lights[c.light].0);
            let Some(Choice::Shadowed { faces, own, drawn }) = self.lamps.get_mut(&id) else {
                out.dropped += 1;
                continue;
            };
            *drawn = true;
            let (origins, size) = match held.tiles(id, *faces) {
                ([], _) => (own.as_slice(), MIN_TILE),
                players => players,
            };
            out.add((c.light, light), origins, size);
        }
        out
    }

    /// Finds each shadowed lamp its tiles again; returns the room left.
    fn settle(&mut self, held: Held, alive: impl Fn(u32) -> bool) -> CellGrid {
        self.lamps.retain(|&id, _| alive(id));
        let mut room = held.room();
        for (&id, choice) in &mut self.lamps {
            let Choice::Shadowed { faces, own, .. } = choice else {
                continue;
            };
            if held.holds(id, *faces) || !own.iter().all(|&o| room.is_free(o, MIN_TILE)) {
                own.clear();
            }
            own.iter().for_each(|&o| room.take(o, MIN_TILE));
        }
        for (&id, choice) in &mut self.lamps {
            let Choice::Shadowed { faces, own, drawn } = choice else {
                continue;
            };
            if !own.is_empty() || held.holds(id, *faces) {
                continue;
            }
            match room.place_last(MIN_TILE, *faces) {
                Some(origins) => *own = origins,
                None => {
                    self.torn |= *drawn;
                    *choice = Choice::Unshadowed;
                }
            }
        }
        room
    }

    fn choose(&mut self, held: Held, frame: &Frame, around: Around, room: &mut CellGrid) {
        let frame = Frame {
            lights: around.lights,
            ..*frame
        };
        let seen = |l: &LocalLight| frame.distance(l) < around.far + l.range;
        for c in ranked(&frame, seen) {
            let (id, faces) = (frame.ids[c.light], faces(&frame.lights[c.light].0));
            if self.lamps.contains_key(&id) {
                continue;
            }
            let own = match held.holds(id, faces) {
                true => Some(Vec::new()),
                false => room.place_last(MIN_TILE, faces),
            };
            let shadowed = |own| Choice::Shadowed {
                faces,
                own,
                drawn: false,
            };
            self.lamps
                .insert(id, own.map_or(Choice::Unshadowed, shadowed));
        }
    }
}
