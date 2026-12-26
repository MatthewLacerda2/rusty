//! A small glow beside a wall, nearer to it than a patch is wide.

use super::*;

/// A patch that lay by the bulb would show it as a blob a cell wide, brighter than the wall there
/// is seen from near.
#[test]
fn gpu_a_bulb_by_a_wall_leaves_no_bright_blob_on_it_from_afar() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = empty(0.0);
    solid(
        &mut scene,
        "back",
        [-10.0, 0.0, -45.2],
        [10.0, 10.0, -45.0],
        WHITE,
    );
    let bulbs = [-3.1f32, 0.0, 3.3];
    for x in bulbs {
        let name = format!("bulb {x}");
        let lo = [x - 0.08, 2.92, -44.95];
        solid(&mut scene, &name, lo, [x + 0.08, 3.08, -44.79], [0.0; 3]);
        scene.materials.get_mut(&name).unwrap().emissive = [20.0; 3];
    }
    let around = |x: f32| {
        let turn = |i| std::f32::consts::TAU * i as f32 / 8.0;
        (0..8).map(move |i| Vec3::new(x + turn(i).cos() * 0.5, 3.0 + turn(i).sin() * 0.5, -45.0))
    };
    let mut seen = Vec::new();
    for z in [-39.0, -25.0, -5.0] {
        let mut cam = Camera::new(Vec3::new(0.0, 3.0, z), -90.0, 0.0);
        cam.fov = 2.0 * (3.6 / (z + 45.0)).atan().to_degrees();
        lens(&mut scene, &cam);
        let mut view = wide(&r);
        frames(&mut r, &mut view, &scene, &cam, 2 * SETTLED);
        let half_a_metre_off = (bulbs.into_iter().flat_map(around))
            .map(|p| lit(&r, &view, &cam, p))
            .fold(0.0, f32::max);
        eprintln!("[surface cache] {z}: at most {half_a_metre_off} half a metre off a bulb");
        seen.push(half_a_metre_off);
    }
    assert!(seen[2] > 0.0);
    assert!(
        seen[1] < 1.5 * seen[0] && seen[2] < 1.5 * seen[0],
        "{seen:?}"
    );
}
