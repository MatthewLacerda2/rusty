mod maestro;
mod rooms;

pub(crate) use rooms::RoomLook;

use glam::Vec3;
use serde::{Deserialize, Serialize};

use rusty_components::{ReverbParams, ReverbZoneComponent};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ReverbState {
    pub params: ReverbParams,
    pub weight: f32,
    pub zones: usize,
    /// The baked zones' part, what the placed ones leave of 1; 0 where there is none.
    pub room: f32,
}

impl ReverbState {
    pub const DRY: ReverbState = ReverbState {
        params: ReverbParams::DRY,
        weight: 0.0,
        zones: 0,
        room: 0.0,
    };
}

impl Default for ReverbState {
    fn default() -> Self {
        Self::DRY
    }
}

pub type ZoneAt<'a> = (Vec3, &'a ReverbZoneComponent);

pub fn weight(distance: f32, min: f32, max: f32) -> f32 {
    if distance <= min {
        1.0
    } else if distance >= max {
        0.0
    } else {
        (max - distance) / (max - min)
    }
}

/// Sums `zones` in the order given, and a float sum depends on it: pass a stable order
/// (`app` sorts by entity id). `room` fills what they leave of 1.
pub fn blend(listener: Vec3, zones: &[ZoneAt], room: Option<ReverbParams>) -> ReverbState {
    let mut total = 0.0;
    let mut count = 0;
    let mut sum = [0.0_f32; 4];
    for (centre, zone) in zones {
        let w = weight(
            listener.distance(*centre),
            zone.min_distance,
            zone.max_distance,
        );
        if w <= 0.0 {
            continue;
        }
        total += w;
        count += 1;
        rooms::add(&mut sum, &zone.params, w);
    }
    let left = if room.is_some() { 1.0 - total } else { 0.0 };
    if let Some(room) = room.filter(|_| left > 0.0) {
        rooms::add(&mut sum, &room, left);
        return ReverbState {
            params: rooms::params(sum).clamped(),
            weight: total,
            zones: count,
            room: left,
        };
    }
    if count == 0 {
        return ReverbState::DRY;
    }
    let [decay_time, pre_delay, damping, wet] = sum;
    let params = ReverbParams {
        decay_time: decay_time / total,
        pre_delay: pre_delay / total,
        damping: damping / total,
        wet: wet / total.max(1.0),
    };
    ReverbState {
        params: params.clamped(),
        weight: total.min(1.0),
        zones: count,
        room: 0.0,
    }
}

#[cfg(test)]
#[path = "reverb_tests.rs"]
mod reverb_tests;
