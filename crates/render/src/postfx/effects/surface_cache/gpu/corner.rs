//! The light where two surfaces meet.

use super::screen::{room, RED};
use super::*;
use crate::motion::gpu_fixture::f16_to_f32;
use crate::readback::read_texture_bytes;
use crate::test_gpu::ssil::{H, W};

/// The light the opaque pass reads, a pixel each.
fn read(r: &Renderer, view: &RenderView) -> Vec<Vec3> {
    let cache = view.post_fx.targets.get::<SurfaceCache>().expect("runs");
    let full = &cache.sized.value().expect("drawn").screen.full.texture;
    let bytes = read_texture_bytes(&r.device, &r.queue, full, (W, H), 8);
    let half = |b: &[u8]| f16_to_f32(u16::from_le_bytes([b[0], b[1]]));
    let texel = |t: &[u8]| Vec3::new(half(&t[..2]), half(&t[2..4]), half(&t[4..6]));
    bytes.chunks(8).map(texel).collect()
}

/// Whether the pixel sees the room's floor or a wall of it, by its walls' inner faces.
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

/// The walls glow red from the sunlit floor; the floor, which sees none of it, stays dark.
#[test]
fn gpu_a_red_floor_and_a_white_wall_keep_their_own_light_up_to_the_corner() {
    let Some(mut r) = renderer() else {
        return;
    };
    let scene = room(true, RED);
    let mut view = ssil::view(&r);
    frames(&mut r, &mut view, &scene, &ssil::eye(0.0), SETTLED);
    // The corner falls on even rows and odd ones.
    for tilt in [0.0, 0.4, 0.8, 1.2] {
        let mut cam = ssil::eye(0.0);
        cam.pitch -= tilt;
        frames(&mut r, &mut view, &scene, &cam, 8);
        let light = read(&r, &view);
        let red = |x, y| light[(y * W + x) as usize].x;
        let (mut most, mut least) = (0.0f32, f32::INFINITY);
        // The columns the back wall fills.
        for x in 20..76 {
            let y = (1..H).find(|&y| sees_floor(&cam, (x, y))).unwrap();
            let wall = red(x, y - 5);
            most = (y..y + 5).fold(most, |m, y| m.max(red(x, y) / wall));
            least = (y - 4..y).fold(least, |m, y| m.min(red(x, y) / wall));
        }
        eprintln!(
            "[surface cache] {tilt}: of the wall's light, the floor {most}, the wall {least}"
        );
        assert!(most < 0.05, "the wall's light on the floor: {most}");
        assert!(least > 0.5, "the floor's light on the wall: {least}");
    }
}
