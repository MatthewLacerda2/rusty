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

/// Tubes `long` metres long, 0.1 m off a wall: its light behind their middles, and past where a
/// tube of 1.2 m ends, from the first ring and from the second.
fn by_tubes(r: &mut Renderer, long: f32) -> [[f32; 2]; 2] {
    let mut scene = empty(0.0);
    let (lo, hi) = ([-12.0, -4.0, -45.2], [12.0, 10.0, -45.0]);
    solid(&mut scene, "back", lo, hi, WHITE);
    // Each elsewhere in its cell.
    let tubes = [
        [-4.3f32, 1.2],
        [0.2, 0.7],
        [4.6, 1.5],
        [-3.7, 4.9],
        [0.9, 5.2],
        [4.1, 4.4],
    ];
    for (i, [x, y]) in tubes.into_iter().enumerate() {
        let name = format!("tube {i}");
        let lo = [x - long / 2.0, y - 0.02, -44.9];
        let hi = [x + long / 2.0, y + 0.02, -44.86];
        solid(&mut scene, &name, lo, hi, [0.0; 3]);
        scene.materials.get_mut(&name).unwrap().emissive = [20.0; 3];
    }
    [10.0f32, 22.0].map(|away| {
        let mut cam = Camera::new(Vec3::new(0.0, 3.0, away - 45.0), -90.0, 0.0);
        cam.fov = 2.0 * (5.2 / away).atan().to_degrees();
        lens(&mut scene, &cam);
        let mut view = wide(r);
        frames(r, &mut view, &scene, &cam, 2 * SETTLED);
        let mean = |across: f32| {
            let about = [-across, across].map(|x| [-0.12, 0.12].map(|y| [x, y]));
            let all = tubes
                .iter()
                .flat_map(|t| about.as_flattened().iter().map(move |a| (t, a)));
            let points = all.map(|(t, a)| Vec3::new(t[0] + a[0], t[1] + a[1], -45.0));
            points.map(|p| lit(r, &view, &cam, p)).sum::<f32>() / 24.0
        };
        let found = [mean(0.0), mean(0.75)];
        eprintln!("[surface cache] {long} m of tube from {away} m: {found:?}");
        found
    })
}

/// The longer is past what a ray is aimed at, so never softened, and its ends add little there.
#[test]
fn gpu_a_wall_behind_a_long_glow_keeps_its_light() {
    let Some(mut r) = renderer() else {
        return;
    };
    let [listed, not] = [1.2, 2.2].map(|long| by_tubes(&mut r, long));
    for ([behind, past], [whole, _]) in listed.into_iter().zip(not) {
        assert!(behind > 0.6 * whole, "{behind} of {whole}");
        assert!(behind > past, "{behind} behind, {past} past the end");
    }
}
