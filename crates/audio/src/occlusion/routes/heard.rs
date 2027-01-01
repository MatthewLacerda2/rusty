use std::f32::consts::PI;

use glam::Vec3;
use rusty_acoustics::net::Route;
use rusty_components::AudioSourceComponent;

use crate::backend::VoiceMix;
use crate::mixer::settings::LOW_PASS_OFF;
use crate::spatial::{self, distance_rolloff, Listener};

/// Decibels a full turn back takes: 6 at a right angle, what a wall's edge leaves of a sound at
/// the brink of its shadow.
pub const BEND_LOSS: f32 = 12.0;
/// Octaves it takes off the cutoff: two right angles stay above `OCCLUDED_CUTOFF`.
pub const BEND_OCTAVES: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Around {
    /// Of the voice's own volume, distance and bends included.
    pub gain: f32,
    pub at: Vec3,
    pub low_pass: f32,
    /// `0` while the wall's sound is the louder, `1` while this is.
    pub lead: f32,
    /// Metres; 0 as the last route fades.
    pub length: f32,
}

impl Around {
    fn extra(&self, wall: VoiceMix, volume: f32) -> f32 {
        self.gain * volume.max(0.0) * wall.spatial_blend
    }

    pub(crate) fn share(&self, wall: VoiceMix, volume: f32) -> f32 {
        match self.extra(wall, volume) {
            extra if extra > 0.0 => extra / (wall.gain + extra),
            _ => 0.0,
        }
    }

    /// Both as one voice, no louder than `clear`, the gain with no wall.
    pub(crate) fn beside(
        &self,
        wall: VoiceMix,
        volume: f32,
        clear: f32,
        ear: &Listener,
    ) -> VoiceMix {
        let share = self.share(wall, volume);
        if share <= 0.0 {
            return wall;
        }
        let towards = spatial::direction(ear, self.at);
        let pan = towards.x * wall.spatial_blend;
        VoiceMix {
            gain: (wall.gain + self.extra(wall, volume)).min(clear),
            pan: wall.pan + (pan - wall.pan) * share,
            direction: wall.direction.lerp(towards, share),
            low_pass: wall.low_pass * (self.low_pass / wall.low_pass).powf(self.lead),
            ..wall
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Heard {
    pub gain: f32,
    pub at: Vec3,
    /// Under an open cutoff.
    pub octaves: f32,
    pub length: f32,
}

impl Heard {
    pub fn by(route: &Route, from: Vec3, to: Vec3, source: &AudioSourceComponent) -> Self {
        let way = route.between(from, to);
        let rolloff = distance_rolloff(way.length, source.initial_distance, source.final_distance);
        let bent = way.turn / PI;
        Self {
            gain: rolloff * 10.0_f32.powf(-BEND_LOSS * bent / 20.0),
            at: route.points()[0],
            octaves: BEND_OCTAVES * bent,
            length: way.length,
        }
    }

    pub fn silent(self) -> Self {
        Self {
            gain: 0.0,
            length: 0.0,
            ..self
        }
    }

    /// Part way from `was`; the length is this one's.
    pub fn after(self, was: Self, part: f32) -> Self {
        let part = part.clamp(0.0, 1.0);
        Self {
            gain: was.gain + (self.gain - was.gain) * part,
            at: was.at.lerp(self.at, part),
            octaves: was.octaves + (self.octaves - was.octaves) * part,
            length: self.length,
        }
    }

    pub fn low_pass(&self) -> f32 {
        LOW_PASS_OFF * (-self.octaves).exp2()
    }
}
