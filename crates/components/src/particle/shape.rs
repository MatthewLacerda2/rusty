use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use rusty_core::random::Random;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub enum EmitShape {
    #[default]
    Point,
    Sphere {
        radius: f32,
    },
    Hemisphere {
        radius: f32,
    },
    /// Full extents in world units.
    Box {
        size: Vec3,
    },
    /// Half-angle in degrees.
    Cone {
        angle: f32,
        radius: f32,
    },
    Circle {
        radius: f32,
    },
    /// `target`'s surface, else its own. `external`: a cleared target is not "my own".
    Mesh {
        #[serde(default)]
        target: Option<u32>,
        #[serde(default)]
        external: bool,
    },
    /// What its own entity's `dissolve` block cuts away on screen, `density` of the pixels.
    Dissolve {
        #[serde(default = "every_pixel")]
        density: f32,
    },
}

fn every_pixel() -> f32 {
    1.0
}

/// Emit from the whole shape, or only from its surface / edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EmitFrom {
    #[default]
    Volume,
    Surface,
}

impl EmitShape {
    pub const NAMES: [&'static str; 8] = [
        "Point",
        "Sphere",
        "Hemisphere",
        "Box",
        "Cone",
        "Circle",
        "Mesh",
        "Dissolve",
    ];

    pub const TARGET_POINTER: &'static str = "/shape/Mesh/target";

    pub fn name(&self) -> &'static str {
        match self {
            Self::Point => "Point",
            Self::Sphere { .. } => "Sphere",
            Self::Hemisphere { .. } => "Hemisphere",
            Self::Box { .. } => "Box",
            Self::Cone { .. } => "Cone",
            Self::Circle { .. } => "Circle",
            Self::Mesh { .. } => "Mesh",
            Self::Dissolve { .. } => "Dissolve",
        }
    }

    pub fn from_parts(name: &str, radius: f32, angle: f32, size: Vec3) -> Option<Self> {
        Some(match name.to_ascii_lowercase().as_str() {
            "point" => Self::Point,
            "sphere" => Self::Sphere { radius },
            "hemisphere" => Self::Hemisphere { radius },
            "box" => Self::Box { size },
            "cone" => Self::Cone { angle, radius },
            "circle" => Self::Circle { radius },
            "mesh" => Self::Mesh {
                target: None,
                external: false,
            },
            "dissolve" => Self::Dissolve {
                density: every_pixel(),
            },
            _ => return None,
        })
    }

    /// Sample one spawn: `(offset from the emitter, unit launch direction)`.
    /// `axis` must be normalised (or zero, which launches nothing).
    pub fn sample(&self, from: EmitFrom, axis: Vec3, rng: &mut Random) -> (Vec3, Vec3) {
        let surface = from == EmitFrom::Surface;
        match *self {
            // `spawn.rs` never gets here with a surface, or for a `Dissolve`.
            Self::Point | Self::Mesh { .. } | Self::Dissolve { .. } => (Vec3::ZERO, axis),
            Self::Sphere { radius } => radial(ball(surface, rng) * radius, axis),
            Self::Hemisphere { radius } => {
                let p = ball(surface, rng);
                let p = if p.dot(axis) < 0.0 {
                    p - 2.0 * p.dot(axis) * axis
                } else {
                    p
                };
                radial(p * radius, axis)
            }
            Self::Box { size } => (box_point(size * 0.5, surface, rng), axis),
            Self::Cone { angle, radius } => cone(angle, radius, surface, axis, rng),
            Self::Circle { radius } => {
                let (u, v) = basis(axis);
                let d = disc(surface, rng);
                let offset = (u * d.x + v * d.y) * radius;
                radial(offset, offset.normalize_or_zero())
            }
        }
    }
}

fn ball(surface: bool, rng: &mut Random) -> Vec3 {
    if surface {
        rng.on_unit_sphere()
    } else {
        rng.inside_unit_sphere()
    }
}

fn disc(surface: bool, rng: &mut Random) -> Vec2 {
    if surface {
        let phi = rng.value() as f32 * std::f32::consts::TAU;
        Vec2::new(phi.cos(), phi.sin())
    } else {
        rng.inside_unit_circle()
    }
}

fn radial(offset: Vec3, fallback: Vec3) -> (Vec3, Vec3) {
    let dir = offset.normalize_or_zero();
    (offset, if dir == Vec3::ZERO { fallback } else { dir })
}

/// Perpendicular to `axis` and each other.
fn basis(axis: Vec3) -> (Vec3, Vec3) {
    if axis == Vec3::ZERO {
        (Vec3::X, Vec3::Z)
    } else {
        axis.any_orthonormal_pair()
    }
}

fn box_point(half: Vec3, surface: bool, rng: &mut Random) -> Vec3 {
    let mut p = Vec3::new(signed(rng), signed(rng), signed(rng));
    if surface {
        let face = rng.range_i64(0, 3) as usize;
        p[face] = p[face].signum();
    }
    p * half
}

fn cone(angle_deg: f32, radius: f32, surface: bool, axis: Vec3, rng: &mut Random) -> (Vec3, Vec3) {
    let (u, v) = basis(axis);
    let angle = angle_deg.to_radians();
    let d = disc(surface, rng);
    let offset = (u * d.x + v * d.y) * radius;
    let (theta, phi) = if surface {
        (angle, d.y.atan2(d.x))
    } else {
        // Volume: uniform over the spherical cap of half-angle `angle`.
        let cos = 1.0 - rng.value() as f32 * (1.0 - angle.cos());
        (
            cos.clamp(-1.0, 1.0).acos(),
            rng.value() as f32 * std::f32::consts::TAU,
        )
    };
    let dir = axis * theta.cos() + (u * phi.cos() + v * phi.sin()) * theta.sin();
    (offset, dir)
}

/// Uniform in `[-1, 1)`.
pub(super) fn signed(rng: &mut Random) -> f32 {
    rng.value() as f32 * 2.0 - 1.0
}

#[cfg(test)]
#[path = "shape_tests.rs"]
mod tests;
