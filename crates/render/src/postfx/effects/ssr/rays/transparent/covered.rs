//! The part of the screen the traced glass covers: nothing is drawn or traced outside it.

use glam::{Mat4, Vec2, Vec3};

/// Texels: where it starts and its size.
pub(super) type Rect = [u32; 4];

/// What a texel's bound and the forward pass's bilinear read reach past the glass.
const MARGIN: f32 = 2.0;

/// The corners, 0 to 1 from the top left, of what holds every one of `bounds` on screen: all of
/// it where one is unknown or reaches behind the eye, `None` with none in view.
pub(super) fn covered(
    view_proj: Mat4,
    bounds: impl Iterator<Item = Option<(Vec3, Vec3)>>,
) -> Option<[Vec2; 2]> {
    let mut all: Option<[Vec2; 2]> = None;
    for bounds in bounds {
        let Some([min, max]) = bounds.and_then(|b| on_screen(view_proj, b)) else {
            return Some([Vec2::ZERO, Vec2::ONE]);
        };
        let [low, high] = all.unwrap_or([min, max]);
        all = Some([low.min(min), high.max(max)]);
    }
    let [low, high] = all?.map(|p| p.clamp(Vec2::ZERO, Vec2::ONE));
    (low.cmplt(high).all()).then_some([low, high])
}

fn on_screen(view_proj: Mat4, (min, max): (Vec3, Vec3)) -> Option<[Vec2; 2]> {
    let mut corners = [Vec2::INFINITY, Vec2::NEG_INFINITY];
    for i in 0..8 {
        let side = |bit: u32| i & bit != 0;
        let corner = Vec3::select(glam::BVec3::new(side(1), side(2), side(4)), max, min);
        let clip = view_proj * corner.extend(1.0);
        if !(clip.w > 1e-4 && clip.is_finite()) {
            return None;
        }
        let ndc = Vec2::new(clip.x, -clip.y) / clip.w;
        let at = ndc * 0.5 + 0.5;
        corners = [corners[0].min(at), corners[1].max(at)];
    }
    Some(corners)
}

/// At least one texel, inside `size`.
pub(super) fn texels([low, high]: [Vec2; 2], (w, h): (u32, u32)) -> Rect {
    let size = Vec2::new(w as f32, h as f32);
    let low = ((low * size).floor() - MARGIN).clamp(Vec2::ZERO, size - 1.0);
    let high = ((high * size).ceil() + MARGIN).clamp(low + 1.0, size);
    let wide = high - low;
    [low.x as u32, low.y as u32, wide.x as u32, wide.y as u32]
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusty_scene::Camera;

    fn view() -> Mat4 {
        Camera::new(Vec3::ZERO, -90.0, 0.0).build_view_projection(1.0)
    }

    fn cube(at: Vec3, half: f32) -> Option<(Vec3, Vec3)> {
        Some((at - half, at + half))
    }

    #[test]
    fn a_far_glass_covers_little_and_two_cover_what_holds_both() {
        let ahead = cube(Vec3::new(0.0, 0.0, -20.0), 0.5);
        let one = covered(view(), [ahead].into_iter()).unwrap();
        let [x, y, w, h] = texels(one, (100, 100));
        assert!((40..50).contains(&x) && (40..50).contains(&y), "{x} {y}");
        assert!((6..14).contains(&w) && w == h, "{w} {h}");
        let aside = cube(Vec3::new(5.0, 0.0, -20.0), 0.5);
        let both = covered(view(), [ahead, aside].into_iter()).unwrap();
        assert_eq!(both[0], one[0]);
        assert!(both[1].x > one[1].x && both[1].y == one[1].y);
    }

    #[test]
    fn one_round_the_eye_or_of_unknown_size_covers_all_and_one_aside_nothing() {
        let all = Some([Vec2::ZERO, Vec2::ONE]);
        assert_eq!(covered(view(), [cube(Vec3::ZERO, 1.0)].into_iter()), all);
        let far = cube(Vec3::new(0.0, 0.0, -20.0), 0.5);
        assert_eq!(covered(view(), [far, None].into_iter()), all);
        let wild = cube(Vec3::new(f32::NAN, 0.0, -20.0), 0.5);
        assert_eq!(covered(view(), [wild].into_iter()), all);
        let aside = cube(Vec3::new(50.0, 0.0, -20.0), 0.5);
        assert_eq!(covered(view(), [aside].into_iter()), None);
        assert_eq!(covered(view(), std::iter::empty()), None);
    }

    #[test]
    fn the_rect_stays_inside_the_smallest_target() {
        let all = [Vec2::ZERO, Vec2::ONE];
        assert_eq!(texels(all, (7, 3)), [0, 0, 7, 3]);
        assert_eq!(texels(all, (1, 1)), [0, 0, 1, 1]);
        let corner = [Vec2::splat(0.999), Vec2::ONE];
        assert_eq!(texels(corner, (100, 50)), [97, 47, 3, 3]);
    }
}
