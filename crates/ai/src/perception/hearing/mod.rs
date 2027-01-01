//! Noises the `"Paths"` perceivers have yet to hear, answered oldest first, so much a tick.

mod place;
mod route;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, VecDeque};

use glam::Vec3;
use rusty_acoustics::net::{Net, Search};
use rusty_acoustics::Solid;
use rusty_components::{HearingMode, Known, Sense};
use rusty_scene::Scene;

use super::stimulus::{alive, remember_late};
use place::{Place, Rays};

/// Whether anything static but these entities is between two places.
pub type Walls<'a> = &'a dyn Fn(Vec3, Vec3, &[u32]) -> bool;

/// What that is, in no order.
pub type Solids<'a> = &'a dyn Fn(Vec3, Vec3, &[u32]) -> Vec<Solid>;

/// Rays a tick, past which no perceiver is asked.
const RAYS: usize = 512;
/// A tick's, as `Search::go_on` counts it.
const WORK: usize = 60_000;
/// Past it a noise is dropped: heard seconds late is worse than never.
const WAITING: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub struct Noise {
    pub point: Vec3,
    pub loudness: f32,
    pub instigator: Option<u32>,
    pub tag: String,
}

#[derive(Clone, Copy)]
pub(super) struct Ear {
    id: u32,
    /// `Memory::ask`'s.
    asked: u64,
}

impl Ear {
    pub fn ask(scene: &mut Scene, id: u32, instigator: Option<u32>) -> Self {
        let asked = instigator.and_then(|by| {
            let mut perceiver = scene.world.ai_perception_mut(id)?;
            Some(perceiver.memory.ask(by))
        });
        let asked = asked.unwrap_or(0);
        Self { id, asked }
    }
}

struct Waiting {
    noise: Noise,
    /// By id.
    ears: Vec<Ear>,
    asked: usize,
    searching: bool,
}

#[derive(Default)]
pub struct Noises {
    waiting: VecDeque<Waiting>,
    search: Search,
    told_unbaked: bool,
    told_full: bool,
}

#[derive(Clone, Copy)]
pub struct Air<'a> {
    pub net: &'a Net,
    /// What an authored place is ahead of the World's.
    pub offset: Vec3,
    pub walls: Walls<'a>,
    pub solids: Solids<'a>,
}

pub struct Heard {
    ear: Ear,
    target: Option<u32>,
    known: Known,
}

pub(super) enum Answer {
    Later,
    Unheard,
    Heard(Option<Vec3>),
}

pub(super) fn by_paths(scene: &Scene, id: u32) -> bool {
    let perceiver = scene.world.ai_perception(id);
    perceiver.is_some_and(|p| p.hearing_mode == HearingMode::Paths)
}

/// Where `id` hears, and how far a noise of `loudness` reaches it.
pub(super) fn ear(scene: &Scene, id: u32, loudness: f32) -> Option<(Vec3, f32)> {
    let p = scene.world.ai_perception(id)?;
    let at = scene.world.world_position(id) + Vec3::Y * p.eye_height;
    Some((at, p.hearing_range * loudness))
}

impl Noises {
    pub fn is_empty(&self) -> bool {
        self.waiting.is_empty()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn shift_origin(&mut self, by: Vec3) {
        for w in &mut self.waiting {
            w.noise.point += by;
        }
    }

    /// For a state digest.
    pub fn write_state(&self, out: &mut Vec<u8>) {
        for w in &self.waiting {
            let n = &w.noise;
            for x in n.point.to_array().iter().chain([&n.loudness]) {
                out.extend(x.to_bits().to_le_bytes());
            }
            out.extend(n.instigator.unwrap_or(u32::MAX).to_le_bytes());
            out.extend(n.tag.as_bytes());
            out.extend([u8::from(w.searching)]);
            let left = w.ears[w.asked..].iter();
            left.for_each(|ear| out.extend(ear.id.to_le_bytes()));
        }
    }

    pub(super) fn tell_unbaked(&mut self) {
        if !std::mem::replace(&mut self.told_unbaked, true) {
            log::warn!(
                "[AIPerception] a perceiver's hearing_mode is Paths and this level has no sound \
                 paths baked: it hears by Radius, through walls. Run Audio.BakePaths()."
            );
        }
    }

    pub(super) fn wait(&mut self, noise: Noise, ears: Vec<Ear>) {
        if self.waiting.len() < WAITING {
            self.waiting.push_back(Waiting {
                noise,
                ears,
                asked: 0,
                searching: false,
            });
        } else if !std::mem::replace(&mut self.told_full, true) {
            log::warn!(
                "[AIPerception] {WAITING} noises already wait for the perceivers that hear by \
                 Paths: the newest are not heard. Report fewer, or quieter ones."
            );
        }
    }

    /// A tick's part.
    pub fn serve(&mut self, scene: &Scene, air: Air) -> Vec<Heard> {
        let mut tick = Tick {
            rays: Rays::new(air),
            work: WORK,
            ears: BTreeMap::new(),
            heard: Vec::new(),
        };
        while let Some(oldest) = self.waiting.front_mut() {
            if !oldest.answer(scene, &mut self.search, &mut tick) {
                break;
            }
            self.waiting.pop_front();
        }
        tick.heard
    }
}

struct Tick<'a> {
    rays: Rays<'a>,
    work: usize,
    ears: BTreeMap<u32, Place>,
    heard: Vec<Heard>,
}

impl Waiting {
    /// Whether all were asked.
    fn answer(&mut self, scene: &Scene, search: &mut Search, tick: &mut Tick) -> bool {
        let noise = &self.noise;
        let offset = tick.rays.air.offset;
        let target = alive(scene, noise.instigator);
        let mut from = Place::new(offset + noise.point, own(scene, target));
        let on = |id: u32| scene.world.is_active_in_hierarchy(id);
        while let Some(&listener) = self.ears.get(self.asked) {
            let id = listener.id;
            if tick.rays.cast >= RAYS || tick.work == 0 {
                return false;
            }
            let reached = ear(scene, id, noise.loudness).filter(|_| on(id));
            let Some((at, reach)) = reached else {
                self.asked += 1;
                continue;
            };
            let place = || Place::new(offset + at, own(scene, Some(id)));
            let to = tick.ears.entry(id).or_insert_with(place);
            let furthest = || {
                let reaches = (self.ears.iter()).filter_map(|e| ear(scene, e.id, noise.loudness));
                reaches.map(|e| e.1).fold(0.0, f32::max)
            };
            let mut ask = route::Ask {
                search: &mut *search,
                searching: &mut self.searching,
                work: &mut tick.work,
            };
            match ask.hear(&mut tick.rays, &mut from, to, reach, furthest) {
                Answer::Later => return false,
                Answer::Unheard => {}
                Answer::Heard(via) => {
                    let mut known = Known::now(Sense::Hearing, noise.point);
                    known.tag.clone_from(&noise.tag);
                    known.via = via;
                    tick.heard.push(Heard {
                        ear: listener,
                        target,
                        known,
                    });
                }
            }
            self.asked += 1;
        }
        true
    }
}

/// Never muffles it.
fn own(scene: &Scene, id: Option<u32>) -> Vec<u32> {
    let up = id
        .into_iter()
        .flat_map(|id| scene.world.self_and_ancestors(id));
    up.collect()
}

pub fn tell(scene: &mut Scene, heard: Vec<Heard>) {
    for h in heard {
        if let Some(mut c) = scene.world.ai_perception_mut(h.ear.id) {
            remember_late(&mut c, h.target, h.known, h.ear.asked);
        }
    }
}
