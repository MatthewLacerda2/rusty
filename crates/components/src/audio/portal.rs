use glam::Vec3;
use serde::{Deserialize, Serialize};

/// A door: while shut, no sound takes a route through its box.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioPortalComponent {
    pub open: bool,
    pub center: Vec3,
    pub size: Vec3,
}

impl Default for AudioPortalComponent {
    fn default() -> Self {
        Self {
            open: true,
            center: Vec3::new(0.0, 1.0, 0.0),
            size: Vec3::new(1.2, 2.2, 0.4),
        }
    }
}

impl crate::FirstClass for AudioPortalComponent {
    const NAME: &'static str = "AudioPortal";
}
