use glam::Vec3;
use serde::{Deserialize, Serialize};

/// A box whose inside `Audio.BakePaths()` makes one zone, where the zones it finds are wrong.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundZoneComponent {
    pub active: bool,
    pub center: Vec3,
    pub size: Vec3,
}

impl Default for SoundZoneComponent {
    fn default() -> Self {
        Self {
            active: true,
            center: Vec3::new(0.0, 1.5, 0.0),
            size: Vec3::new(4.0, 3.0, 4.0),
        }
    }
}

impl crate::FirstClass for SoundZoneComponent {
    const NAME: &'static str = "SoundZone";
}
