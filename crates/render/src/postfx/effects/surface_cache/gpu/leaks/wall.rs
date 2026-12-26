//! Two rooms, a lamp in one, and a wall of 10 cm between them over one floor.

use super::*;

/// 5 m either side of the wall at `x`, open to the camera.
fn rooms(x: f32) -> Scene {
    let mut scene = empty(0.0);
    let mut wall = |name, lo: [f32; 3], hi: [f32; 3]| {
        let along = |p: [f32; 3]| [x + p[0], p[1], p[2]];
        solid(&mut scene, name, along(lo), along(hi), WHITE);
    };
    wall("ground", [-5.0, -0.2, -5.0], [5.0, 0.0, 0.0]);
    wall("roof", [-5.2, 3.0, -5.2], [5.2, 3.2, 0.2]);
    wall("between", [-0.05, 0.0, -5.0], [0.05, 3.0, 0.0]);
    wall("back", [-5.2, -0.2, -5.2], [5.2, 3.0, -5.0]);
    wall("left", [-5.2, 0.0, -5.0], [-5.0, 3.0, 0.0]);
    wall("right", [5.0, 0.0, -5.0], [5.2, 3.0, 0.0]);
    lamp(&mut scene, [x - 2.5, 2.0, -2.5], 20.0, 12.0);
    scene
}

/// From each ring, the wall anywhere in its cell. The last ring's 4 m cells leave a little.
#[test]
fn gpu_a_dark_room_stays_dark_along_a_thin_wall_with_a_lit_room_behind_it() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut bad = Vec::new();
    for (away, x, most) in [
        (5.0, 0.0, 0.005),
        (5.0, 0.45, 0.005),
        (25.0, 0.2, 0.005),
        (50.0, 0.0, 0.005),
        (90.0, 0.0, 0.12),
    ] {
        let mut scene = rooms(x);
        let cam = at(&mut scene, Vec3::new(x + 0.5, 0.0, -1.5), away);
        let mut view = wide(&r);
        frames(&mut r, &mut view, &scene, &cam, 2 * SETTLED);
        let bright = (slots(&r, &view).iter())
            .filter(|p| p.at().x < x && p.at().y < 0.1 && p.faces(Vec3::Y))
            .map(|p| p.irradiance().x)
            .fold(0.0, f32::max);
        let dark = [0.1, 0.3, 0.6, 1.0, 1.5, 2.2]
            .map(|off| lit(&r, &view, &cam, Vec3::new(x + off, 0.0, -1.5)));
        let worst = dark.into_iter().fold(0.0, f32::max) / bright;
        eprintln!("[surface cache] {away} m off, the wall at {x}: {worst} of {bright} leaks");
        assert!(bright > 0.5, "{bright}");
        if worst > most {
            bad.push((away, x, dark));
        }
    }
    assert!(bad.is_empty(), "{bad:?}");
}
