//! `forward/grass.wgsl` fades each clump by the rule that cuts a cell's draw short here.

use rusty_components::Projection;
use rusty_scene::Camera;

/// A clump is whole once its share is this many times its rank.
const FADE: f32 = 1.2;
/// The last part of the draw distance.
const END: f32 = 0.25;
pub(super) const WIDEST: f32 = 4.0;
/// Of the screen's height: how small a clump looks once others go.
const SMALL: f32 = 0.08;

/// Mirrored by `clump_thin` in `forward/bindings.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Thin {
    /// Metres every clump stands to.
    pub whole: f32,
    pub reach: f32,
    /// One over the clump mesh's height, 0 for one with none.
    pub over_height: f32,
    /// 0 in a capture, where nothing smooths a dither.
    pub dithers: f32,
}

impl Thin {
    pub(super) fn whole_to(size: f32, cam: &Camera) -> f32 {
        const FAR: f32 = 1e6;
        if matches!(cam.projection, Projection::Orthographic { .. }) {
            return FAR;
        }
        let half_fov = (cam.fov.to_radians() * 0.5).tan();
        let whole = size / (2.0 * SMALL * half_fov);
        if whole.is_finite() {
            whole.clamp(0.0, FAR)
        } else {
            FAR
        }
    }

    /// Over 1 where all are whole.
    fn share(&self, distance: f32) -> f32 {
        if distance >= self.reach {
            return 0.0;
        }
        let near = self.whole / distance.max(1e-3);
        FADE * near * near * ((self.reach - distance) / (END * self.reach)).min(1.0)
    }

    /// How many of a cell's first `clumps` its nearest point keeps.
    pub(super) fn standing(&self, clumps: u32, nearest: f32) -> u32 {
        let kept = clumps as f32 * self.share(nearest).min(1.0);
        (kept.ceil() as u32).min(clumps)
    }

    pub(super) fn widened(&self, distance: f32) -> f32 {
        (distance / self.whole.max(1e-3)).clamp(1.0, WIDEST)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THIN: Thin = Thin {
        whole: 10.0,
        reach: 100.0,
        over_height: 1.0,
        dithers: 1.0,
    };

    #[test]
    fn all_stand_near_ever_fewer_farther_and_none_at_the_end() {
        let at = |d| THIN.standing(1000, d);
        assert_eq!(
            [at(0.0), at(10.0), at(100.0), at(300.0)],
            [1000, 1000, 0, 0]
        );
        let counts: Vec<u32> = (11..=100).map(|d| at(d as f32)).collect();
        assert!(counts.windows(2).all(|w| w[0] >= w[1]), "{counts:?}");
        assert!((at(20.0) as i32 - 300).abs() <= 1, "{}", at(20.0));
        assert!(at(95.0) < at(75.0) / 4, "the last go together");
        assert_eq!(THIN.standing(0, 0.0), 0);
    }

    #[test]
    fn a_reach_of_0_or_a_size_of_0_draws_none_and_makes_no_nan() {
        let none = Thin { reach: 0.0, ..THIN };
        assert_eq!(none.standing(9, 0.0), 0);
        let flat = Thin { whole: 0.0, ..THIN };
        assert_eq!(flat.standing(9, 5.0), 0);
        assert_eq!(flat.widened(5.0), WIDEST);
    }

    #[test]
    fn a_scope_sees_the_field_whole_farther_off() {
        let mut cam = Camera::new(glam::Vec3::ZERO, 0.0, 0.0);
        cam.fov = 60.0;
        let hip = Thin::whole_to(0.4, &cam);
        assert!((hip - 4.33).abs() < 0.01, "{hip}");
        cam.fov = 6.0;
        assert!(Thin::whole_to(0.4, &cam) > 10.0 * hip);
        cam.projection = Projection::Orthographic { size: 9.0 };
        assert_eq!(Thin::whole_to(0.4, &cam), 1e6);
    }
}
