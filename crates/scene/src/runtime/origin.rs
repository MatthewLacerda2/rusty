//! How far Play has shifted the World from authored space: `authored = world + offset()`.
//! It lives on `LoadedScenes`, the scenes whose authored space it is, and goes with them on
//! Stop.

use glam::{DVec3, IVec3, Vec3};

pub use rusty_core::settings::origin::{OriginSettings, ORIGIN_STEP};

/// Steps per axis the World may shift at most: about a million kilometres, well inside `i32`.
pub const MAX_ORIGIN_STEPS: i32 = 1 << 20;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FloatingOrigin {
    /// `None` follows the main camera.
    pub focus: Option<u32>,
    cells: IVec3,
    /// Warned of a refused shift.
    refused: bool,
}

impl FloatingOrigin {
    pub fn offset(&self) -> DVec3 {
        self.cells.as_dvec3() * f64::from(ORIGIN_STEP)
    }

    pub fn offset_f32(&self) -> Vec3 {
        self.cells.as_vec3() * ORIGIN_STEP
    }

    pub fn is_zero(&self) -> bool {
        self.cells == IVec3::ZERO
    }

    /// Steps per far horizontal axis, rounded: the focus lands within half a step of zero.
    /// Never vertical: heights (fog, a sea level) stay authored.
    pub fn plan(&mut self, at: Vec3, settings: &OriginSettings) -> Option<IVec3> {
        if !settings.enabled || !at.is_finite() {
            return None;
        }
        let far = (at * Vec3::new(1.0, 0.0, 1.0)).abs();
        let far = far.cmpgt(Vec3::splat(settings.threshold));
        if !far.any() {
            return None;
        }
        let steps = Vec3::select(far, (at / ORIGIN_STEP).round(), Vec3::ZERO);
        let Some(steps) = self.in_range(steps) else {
            if !self.refused {
                log::warn!(
                    "[Scene] floating origin: the focus at {at} is past the {} m the World can shift; \
                     it stays where it is",
                    f64::from(MAX_ORIGIN_STEPS) * f64::from(ORIGIN_STEP)
                );
            }
            self.refused = true;
            return None;
        };
        self.refused = false;
        (steps != IVec3::ZERO).then_some(steps)
    }

    fn in_range(&self, steps: Vec3) -> Option<IVec3> {
        let limit = MAX_ORIGIN_STEPS as f32;
        if steps.abs().cmpgt(Vec3::splat(limit)).any() {
            return None;
        }
        let steps = steps.as_ivec3();
        let cells = self.cells.checked_add(steps)?;
        (cells.abs().max_element() <= MAX_ORIGIN_STEPS).then_some(steps)
    }

    /// Returns what every World position moves by: nothing past `MAX_ORIGIN_STEPS`.
    pub fn shift(&mut self, steps: IVec3) -> Vec3 {
        let cells = self.cells.checked_add(steps);
        let Some(cells) = cells.filter(|c| c.abs().max_element() <= MAX_ORIGIN_STEPS) else {
            return Vec3::ZERO;
        };
        self.cells = cells;
        (-steps).as_vec3() * ORIGIN_STEP
    }

    pub fn steps(&self) -> IVec3 {
        self.cells
    }
}

#[cfg(test)]
#[path = "origin_tests.rs"]
mod origin_tests;
