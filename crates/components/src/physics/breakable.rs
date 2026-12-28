//! A whole whose pieces hang inactive beneath it. A piece cut loose carries one of its own,
//! which counts its age.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BreakableComponent {
    /// One hit's damage, not a health.
    pub damage_threshold: f32,
    /// N·s in one tick; `0` never.
    pub impact_threshold: f32,
    /// N·s, shared by the pieces' mass.
    pub impulse: f32,
    /// Seconds a piece stays; `0` for good.
    pub lifetime: f32,
    pub broken: bool,
    /// On a piece cut loose: the ticks since.
    pub loose: Option<u32>,
}

impl Default for BreakableComponent {
    fn default() -> Self {
        Self {
            damage_threshold: 1.0,
            impact_threshold: 0.0,
            impulse: 2.0,
            lifetime: 10.0,
            broken: false,
            loose: None,
        }
    }
}

impl crate::FirstClass for BreakableComponent {
    const NAME: &'static str = "Breakable";
}
