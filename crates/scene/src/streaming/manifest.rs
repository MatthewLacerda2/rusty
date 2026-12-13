use std::collections::BTreeSet;

use glam::Vec3;
use serde::{Deserialize, Serialize};

/// One piece of the world: a scene file and the box it fills (world space, unshifted).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    /// Relative to the manifest's folder, `/`-separated.
    pub scene: String,
    pub min: Vec3,
    pub max: Vec3,
}

/// A world cut into pieces. Paths are relative to the manifest, so the folder moves whole.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct WorldManifest {
    /// The always-loaded scene (Unreal's persistent level). Required: the last loaded
    /// scene cannot be unloaded, so a world with no base has nothing to stand on.
    pub base: String,
    /// The grid cell the world was cut on.
    pub cell: Vec3,
    pub pieces: Vec<Piece>,
}

impl WorldManifest {
    /// Indices of the pieces whose box lies within `range` of `point`: the distance from
    /// the point to the box in 3D (0 inside it), so a deck above a street is not near
    /// the street unless `range` reaches. A box exactly `range` away counts. A NaN or
    /// negative `range` selects nothing.
    pub fn pieces_within(&self, point: Vec3, range: f32) -> BTreeSet<usize> {
        if range.is_nan() || range < 0.0 {
            return BTreeSet::new();
        }
        let limit = range * range;
        self.pieces
            .iter()
            .enumerate()
            .filter(|(_, piece)| piece.distance_squared(point) <= limit)
            .map(|(index, _)| index)
            .collect()
    }
}

impl Piece {
    fn distance_squared(&self, point: Vec3) -> f32 {
        let outside = (self.min - point).max(point - self.max).max(Vec3::ZERO);
        outside.length_squared()
    }
}
