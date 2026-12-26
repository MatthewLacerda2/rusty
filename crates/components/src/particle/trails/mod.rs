//! The *Trails* module (Unity's *Trails*, Niagara's *Ribbon Renderer*): a ribbon behind a
//! `Cpu` particle. [`ParticleTrails`] is what is saved; [`TrailStore`] what Play records.

mod store;
#[cfg(test)]
mod tests;

pub use store::{TrailRef, TrailStore, TRAIL_POINTS};

use serde::{Deserialize, Serialize};

use crate::RibbonStyle;
use rusty_core::curve::{Curve, Gradient};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ParticleTrails {
    /// The share of particles that draw a trail, 0 to 1; 0 is off.
    pub ratio: f32,
    /// Seconds a point lives.
    pub time: f32,
    /// World units the particle must move before a new point starts.
    pub min_vertex_distance: f32,
    pub style: RibbonStyle,
}

impl Default for ParticleTrails {
    fn default() -> Self {
        Self {
            ratio: 0.0,
            time: 0.5,
            min_vertex_distance: 0.1,
            // As `TrailComponent`'s: tapering from 0.1 to nothing and fading out.
            style: RibbonStyle {
                width: Curve::linear(0.1, 0.0),
                color: Gradient::fade_out(),
                ..RibbonStyle::default()
            },
        }
    }
}
