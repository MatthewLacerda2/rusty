use serde::{Deserialize, Serialize};

/// Metres: the half-extent of the box a scene with no static geometry bakes over.
pub const EMPTY_SCENE_HALF_EXTENT: f32 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct NavBounds {
    pub min_x: f32,
    pub max_x: f32,
    pub min_z: f32,
    pub max_z: f32,
}

impl NavBounds {
    /// A test hook: other crates' tests build their bounds with it.
    pub const fn new(min_x: f32, max_x: f32, min_z: f32, max_z: f32) -> Self {
        Self {
            min_x,
            max_x,
            min_z,
            max_z,
        }
    }

    pub const EMPTY_SCENE: Self = Self {
        min_x: -EMPTY_SCENE_HALF_EXTENT,
        max_x: EMPTY_SCENE_HALF_EXTENT,
        min_z: -EMPTY_SCENE_HALF_EXTENT,
        max_z: EMPTY_SCENE_HALF_EXTENT,
    };

    /// Moved by `dx` on x and `dz` on z: a floating-origin shift between authored and World space.
    pub fn moved(self, dx: f32, dz: f32) -> Self {
        Self::new(
            self.min_x + dx,
            self.max_x + dx,
            self.min_z + dz,
            self.max_z + dz,
        )
    }

    /// The bake ignores an invalid override, falling back to the derived bounds.
    pub fn is_valid(&self) -> bool {
        let finite = [self.min_x, self.max_x, self.min_z, self.max_z]
            .iter()
            .all(|v| v.is_finite());
        finite && self.min_x < self.max_x && self.min_z < self.max_z
    }
}
