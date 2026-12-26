//! Parts packed closer than a pixel's neighbours: no normal to rebuild, no patch of their own.

use super::*;

/// Two rows of pipes 44 m off, before a lit wall.
fn pipes(wide: f32, gap: f32) -> Scene {
    let mut scene = empty(0.0);
    let (ground, back) = ([-20.0, -0.2, -48.0], [-20.0, 0.0, -48.2]);
    solid(&mut scene, "ground", ground, [20.0, 0.0, 5.0], WHITE);
    solid(&mut scene, "back", back, [20.0, 20.0, -48.0], WHITE);
    lamp(&mut scene, [0.0, 5.0, -35.0], 200.0, 30.0);
    for row in 0..2 {
        let z = -44.0 + row as f32 * 0.3;
        for i in 0..(8.0 / gap) as i32 {
            let x = -4.0 + i as f32 * gap + row as f32 * 0.04;
            let name = format!("pipe {row} {i}");
            let hi = [x + wide, 6.0, z + wide];
            solid(&mut scene, &name, [x, 0.0, z], hi, WHITE);
        }
    }
    scene
}

#[test]
fn gpu_no_pixel_among_close_set_pipes_is_left_black() {
    let Some(mut r) = renderer() else {
        return;
    };
    for (across, gap) in [(0.05, 0.15), (0.03, 0.1)] {
        let mut scene = pipes(across, gap);
        let mut cam = Camera::new(Vec3::new(0.0, 3.0, 0.0), -90.0, 0.0);
        cam.fov = 20.0;
        lens(&mut scene, &cam);
        let mut view = wide(&r);
        frames(&mut r, &mut view, &scene, &cam, 2 * SETTLED);
        let all = read(&r, &view);
        // Of the pipes' own 96 by 67 pixels.
        let among = (62..129).flat_map(|y| (80..176).map(move |x| (y * 256 + x) as usize));
        let black = among.filter(|&at| all[at][0] < 1e-3).count();
        eprintln!("[surface cache] pipes of {across} m: {black} black pixels");
        assert_eq!(black, 0, "{across} m");
    }
}
