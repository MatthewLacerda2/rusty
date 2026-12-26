//! The light where two surfaces meet.

use super::screen::{room, RED};
use super::*;
use crate::motion::gpu_fixture::f16_to_f32;
use crate::readback::read_texture_bytes;
use crate::test_gpu::ssil::{H, W};
use rusty_scene::camera::set_view_orientation;

pub(super) fn read(r: &Renderer, view: &RenderView) -> Vec<Vec3> {
    let cache = view.post_fx.targets.get::<SurfaceCache>().expect("runs");
    let full = &cache.sized.value().expect("drawn").screen.full.texture;
    let bytes = read_texture_bytes(&r.device, &r.queue, full, (W, H), 8);
    let half = |b: &[u8]| f16_to_f32(u16::from_le_bytes([b[0], b[1]]));
    let texel = |t: &[u8]| Vec3::new(half(&t[..2]), half(&t[2..4]), half(&t[4..6]));
    bytes.chunks(8).map(texel).collect()
}

/// By the room's inner faces.
fn sees_floor(cam: &Camera, (x, y): (u32, u32)) -> bool {
    let to_world = (cam.build_view_projection(W as f32 / H as f32)).inverse();
    let ndc = Vec3::new(
        (x as f32 + 0.5) / W as f32 * 2.0 - 1.0,
        1.0 - (y as f32 + 0.5) / H as f32 * 2.0,
        0.5,
    );
    let way = to_world.project_point3(ndc) - cam.position;
    let to = |face: f32, axis: usize| {
        let t = (face - cam.position[axis]) / way[axis];
        if t > 0.0 {
            t
        } else {
            f32::INFINITY
        }
    };
    to(0.05, 1) < to(-6.0, 2).min(to(3.0, 0)).min(to(-3.0, 0))
}

/// In pixels down from the view's middle.
fn corner_at(cam: &Camera) -> f32 {
    let down = (1.45f32 / 6.0).atan() + cam.pitch.to_radians();
    down.tan() / (cam.fov.to_radians() / 2.0).tan() * H as f32 / 2.0
}

fn aim(cam: &mut Camera, corner: f32) {
    for _ in 0..8 {
        cam.pitch += (corner - corner_at(cam)) * 0.6;
    }
    assert!((corner_at(cam) - corner).abs() < 1e-3, "{}", cam.pitch);
}

/// The most of the wall's light on five pixels of floor, the least on four of wall. `rolled`: the
/// lines are rows, less those by the right wall, where the light itself halves in five pixels.
fn across(light: &[Vec3], cam: &Camera, rolled: bool) -> (f32, f32) {
    let px = |line, along| if rolled { (along, line) } else { (line, along) };
    let red = |line, along| {
        let (x, y) = px(line, along);
        light[(y * W + x) as usize].x
    };
    let (lines, long) = if rolled { (12..64, W) } else { (20..76, H) };
    let (mut most, mut least) = (0.0f32, f32::INFINITY);
    for line in lines {
        let first = (1..long).find(|&along| sees_floor(cam, px(line, along)));
        let first = first.unwrap();
        let wall = red(line, first - 5);
        most = (first..first + 5).fold(most, |m, a| m.max(red(line, a) / wall));
        least = (first - 4..first).fold(least, |m, a| m.min(red(line, a) / wall));
    }
    (most, least)
}

/// The walls glow red from the sunlit floor; the floor, which sees none of it on its first
/// bounce, stays dark.
#[test]
fn gpu_a_red_floor_and_a_white_wall_keep_their_own_light_up_to_the_corner() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = room(true, RED);
    BOUNCES.set(1.0);
    let mut view = ssil::view(&r);
    frames(&mut r, &mut view, &scene, &ssil::eye(0.0), SETTLED);
    let mut bad = Vec::new();
    for rolled in [false, true] {
        // An even line's centre and an odd one's: a pixel barely of the floor is nearer the wall's.
        for line in [2.5, 1.5] {
            for off in [
                -0.4, -0.2, -0.15, -0.09, -0.05, -0.02, 0.02, 0.05, 0.09, 0.2,
            ] {
                let mut cam = ssil::eye(0.0);
                aim(&mut cam, line + off);
                // Rolled, the view's right is down.
                let (yaw, pitch, roll) = (cam.yaw, cam.pitch, if rolled { -90.0 } else { 0.0 });
                set_view_orientation(&mut cam, &mut scene, yaw, pitch, roll);
                frames(&mut r, &mut view, &scene, &cam, 8);
                let (most, least) = across(&read(&r, &view), &cam, rolled);
                let row = format!(
                    "rolled {rolled}, corner {line}{off:+}: floor {most:.3}, wall {least:.3}"
                );
                eprintln!("[surface cache] of the wall's light, {row}");
                if most > 0.05 || least < 0.5 {
                    bad.push(row);
                }
            }
        }
    }
    BOUNCES.set(3.0);
    assert!(bad.is_empty(), "light crossed the corner: {bad:#?}");
}
