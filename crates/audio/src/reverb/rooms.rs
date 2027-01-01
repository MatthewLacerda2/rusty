//! The reverb of the baked zone the listener stands in, with no `AudioReverbZone` placed.

use std::sync::Arc;

use glam::Vec3;

use crate::maestro::AudioMaestro;
use rusty_acoustics::{SoundPaths, Zone};
use rusty_components::ReverbParams;

/// The last look, kept while nothing it read has changed.
#[derive(Default)]
pub(crate) struct RoomLook {
    at: Vec3,
    sets: Vec<Arc<SoundPaths>>,
    settled: bool,
    pub heard: Option<ReverbParams>,
}

impl RoomLook {
    fn is_of(&self, at: Vec3, sets: &[&Arc<SoundPaths>]) -> bool {
        let same = |(a, b): (&Arc<SoundPaths>, &&Arc<SoundPaths>)| Arc::ptr_eq(a, b);
        self.at == at && self.sets.len() == sets.len() && self.sets.iter().zip(sets).all(same)
    }
}

impl AudioMaestro {
    /// Looks only when the listener or the sets have changed, and once more the tick after: a
    /// scene that joins has its colliders a tick later. `at` is where the sets were baked.
    pub fn hear_rooms(&mut self, at: Vec3, sets: &[&Arc<SoundPaths>], sees: impl Fn(Vec3) -> bool) {
        let same = self.room.is_of(at, sets);
        if same && self.room.settled {
            return;
        }
        self.room = RoomLook {
            at,
            sets: sets.iter().map(|&s| s.clone()).collect(),
            settled: same,
            heard: heard(at, sets, sees),
        };
    }
}

/// `None` outside every zone.
fn heard(at: Vec3, sets: &[&Arc<SoundPaths>], sees: impl Fn(Vec3) -> bool) -> Option<ReverbParams> {
    let places = sets.iter().filter_map(|s| Some((s, s.place(at, &sees)?)));
    let (paths, place) = places.min_by(|a, b| a.1.far.total_cmp(&b.1.far))?;
    let shares = paths.shares(at, place.zone).into_iter();
    let parts = shares.map(|(z, part)| (of_zone(&paths.zones[z]), part));
    let mut all = [0.0_f32; 4];
    for (p, part) in parts {
        add(&mut all, &p, part);
    }
    Some(params(all))
}

fn of_zone(zone: &Zone) -> ReverbParams {
    ReverbParams::of_room(zone.echo.length, zone.echo.absorption)
}

pub(super) fn add(sum: &mut [f32; 4], p: &ReverbParams, part: f32) {
    let of = [p.decay_time, p.pre_delay, p.damping, p.wet];
    sum.iter_mut().zip(of).for_each(|(s, v)| *s += part * v);
}

pub(super) fn params([decay_time, pre_delay, damping, wet]: [f32; 4]) -> ReverbParams {
    ReverbParams {
        decay_time,
        pre_delay,
        damping,
        wet,
    }
}

#[cfg(test)]
#[path = "rooms_tests.rs"]
mod tests;
