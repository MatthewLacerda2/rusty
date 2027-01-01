//! Noises the `"Paths"` perceivers have yet to hear, answered oldest first, so much a tick.

mod place;
mod route;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, VecDeque};

use glam::Vec3;
use rusty_acoustics::net::{Net, Search};
use rusty_acoustics::OCCLUDED_GAIN;
use rusty_components::{HearingMode, Known, Sense};
use rusty_scene::Scene;

use super::stimulus::{alive, remember};
use place::{Place, Rays};

/// Whether anything static but these entities is between two places.
pub type Walls<'a> = &'a dyn Fn(Vec3, Vec3, &[u32]) -> bool;

/// Rays a tick, past which no perceiver is asked.
const RAYS: usize = 512;
/// A tick's, as `Search::go_on` counts it.
const WORK: usize = 30_000;
/// Past it a noise is dropped: heard seconds late is worse than never.
const WAITING: usize = 64;

#[derive(Clone, Debug, PartialEq)]
pub struct Noise {
    pub point: Vec3,
    pub loudness: f32,
    pub instigator: Option<u32>,
    pub tag: String,
}

struct Waiting {
    noise: Noise,
    /// By id.
    ears: Vec<u32>,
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
}

pub struct Heard {
    ear: u32,
    target: Option<u32>,
    known: Known,
}

pub(super) enum Answer {
    Later,
    Unheard,
    Heard(Option<Vec3>),
}

/// Of a sound, what a wall lets through.
fn lets_through() -> f32 {
    OCCLUDED_GAIN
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
            left.for_each(|ear| out.extend(ear.to_le_bytes()));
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

    pub(super) fn wait(&mut self, noise: Noise, ears: Vec<u32>) {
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

    /// A tick's part, for `tell`.
    pub fn serve(&mut self, scene: &Scene, air: Air) -> Vec<Heard> {
        let mut heard = Vec::new();
        let (mut rays, mut work) = (Rays::new(air), WORK);
        let mut ears = BTreeMap::new();
        while let Some(oldest) = self.waiting.front_mut() {
            let search = &mut self.search;
            if !oldest.answer(scene, search, &mut rays, &mut work, &mut ears, &mut heard) {
                break;
            }
            self.waiting.pop_front();
        }
        heard
    }
}

impl Waiting {
    fn answer(
        &mut self,
        scene: &Scene,
        search: &mut Search,
        rays: &mut Rays,
        work: &mut usize,
        ears: &mut BTreeMap<u32, Place>,
        heard: &mut Vec<Heard>,
    ) -> bool {
        let noise = &self.noise;
        let target = alive(scene, noise.instigator);
        let mut from = Place::new(rays.air.offset + noise.point, own(scene, target));
        let on = |id: u32| scene.world.is_active_in_hierarchy(id);
        while let Some(&id) = self.ears.get(self.asked) {
            if rays.cast >= RAYS || *work == 0 {
                return false;
            }
            self.asked += 1;
            let Some((at, reach)) = ear(scene, id, noise.loudness).filter(|_| on(id)) else {
                continue;
            };
            let place = || Place::new(rays.air.offset + at, own(scene, Some(id)));
            let to = ears.entry(id).or_insert_with(place);
            let furthest = || {
                let reaches = self
                    .ears
                    .iter()
                    .filter_map(|&e| ear(scene, e, noise.loudness));
                reaches.map(|e| e.1).fold(0.0, f32::max)
            };
            let mut ask = route::Ask {
                search: &mut *search,
                searching: &mut self.searching,
                work: &mut *work,
            };
            match ask.hear(rays, &mut from, to, reach, furthest) {
                Answer::Later => {
                    self.asked -= 1;
                    return false;
                }
                Answer::Unheard => {}
                Answer::Heard(via) => {
                    let mut known = Known::now(Sense::Hearing, noise.point);
                    known.tag.clone_from(&noise.tag);
                    known.via = via;
                    heard.push(Heard {
                        ear: id,
                        target,
                        known,
                    });
                }
            }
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
        if let Some(mut c) = scene.world.ai_perception_mut(h.ear) {
            remember(&mut c, h.target, h.known);
        }
    }
}
