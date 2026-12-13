//! Motion warping's targets (`Animator.SetWarpTarget`): runtime state, never saved.

use glam::Vec3;

/// The entity's origin, world space, and its facing (radians, as root motion's yaw).
#[derive(Clone, Debug, PartialEq)]
pub struct WarpTarget {
    pub name: String,
    pub position: Vec3,
    pub yaw: Option<f32>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WarpTargets(Vec<WarpTarget>);

impl WarpTargets {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, name: &str) -> Option<&WarpTarget> {
        self.0.iter().find(|t| t.name == name)
    }

    pub fn set(&mut self, target: WarpTarget) {
        match self.0.iter_mut().find(|t| t.name == target.name) {
            Some(slot) => *slot = target,
            None => self.0.push(target),
        }
    }

    pub fn clear(&mut self, name: &str) -> bool {
        let before = self.0.len();
        self.0.retain(|t| t.name != name);
        self.0.len() != before
    }

    pub fn iter(&self) -> impl Iterator<Item = &WarpTarget> {
        self.0.iter()
    }
}
