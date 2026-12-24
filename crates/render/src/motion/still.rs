//! Which translucents TAA's `Auto` reactivity leaves to the history (`docs/api/Graphics.md`,
//! *Translucents are reactive*).

use glam::{DVec4, Mat4, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Eye {
    At(Vec3),
    /// Orthographic: no point.
    Parallel,
}

/// `None` once the camera travelled: only a turn or a zoom moves a translucent on screen as the
/// surface behind it, whose motion reprojects it.
pub(crate) fn steady_eye(now: Mat4, last: Mat4) -> Option<Eye> {
    // The point that projects to no pixel.
    let eye = now.as_dmat4().inverse() * DVec4::Z;
    let parallel = eye.w.abs() <= 1e-12 * eye.truncate().length();
    let eye = eye / if parallel { eye.length() } else { eye.w };
    // Metres, with what an `f32` loses far from the origin.
    let slack = 1e-4 + 1e-6 * eye.truncate().length();
    let then = last.as_dmat4() * eye;
    let steady = then.x.abs() <= slack && then.y.abs() <= slack && then.w.abs() <= slack;
    steady.then_some(match parallel {
        true => Eye::Parallel,
        false => Eye::At(eye.truncate().as_vec3()),
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Sphere {
    pub centre: Vec3,
    pub radius: f32,
}

impl Sphere {
    /// Unknown bounds reach everywhere.
    pub(crate) fn around(bounds: Option<(Vec3, Vec3)>) -> Self {
        let (min, max) = bounds.unwrap_or((Vec3::NEG_INFINITY, Vec3::INFINITY));
        let radius = (max - min).length() * 0.5;
        let centre = match radius.is_finite() {
            true => (min + max) * 0.5,
            false => Vec3::ZERO,
        };
        Self { centre, radius }
    }

    pub(crate) fn grown(self, by: f32) -> Self {
        Self {
            radius: self.radius + by,
            ..self
        }
    }
}

/// Whether the two can share a pixel.
pub(crate) fn overlap(eye: Eye, a: Sphere, b: Sphere) -> bool {
    let Eye::At(eye) = eye else { return true };
    let (to_a, to_b) = (a.centre - eye, b.centre - eye);
    let outside = |to: Vec3, s: Sphere| to.length() > s.radius;
    if !(outside(to_a, a) && outside(to_b, b)) {
        return true;
    }
    let half = |to: Vec3, s: Sphere| (s.radius / to.length()).asin();
    to_a.angle_between(to_b) <= half(to_a, a) + half(to_b, b)
}

#[cfg(test)]
#[path = "still_tests.rs"]
mod tests;
