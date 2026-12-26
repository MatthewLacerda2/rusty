//! Things that move: what they cover, what they stop and what they carry.

use super::*;

const AWAY: Vec3 = Vec3::new(0.0, 50.0, 0.0);

fn place(scene: &mut Scene, id: u32, at: Vec3) {
    scene.world.transform_mut(id).unwrap().position = at;
}

/// The floor by it is lit as by one that always stood there: no patch now under it shows.
#[test]
fn gpu_a_crate_that_lands_leaves_no_blotch_about_it() {
    let Some(mut r) = renderer() else {
        return;
    };
    let stands = Vec3::new(0.0, 0.8, 0.0);
    for fixed in [true, false] {
        let mut scene = empty(0.3);
        let (lo, hi) = ([-10.0, -0.2, -10.0], [10.0, 0.0, 10.0]);
        solid(&mut scene, "ground", lo, hi, WHITE);
        let id = solid(&mut scene, "crate", [-0.8; 3], [0.8; 3], [0.0; 3]);
        scene.world.set_static(id, fixed);
        let cam = at(&mut scene, Vec3::ZERO, 8.0);
        let [mut view, mut fresh] = [0, 1].map(|_| wide(&r));
        let mut look = |view: &mut RenderView, scene: &Scene, n| {
            frames(&mut r, view, scene, &cam, n);
            [-3, -2, -1, 0, 1, 2, 3].map(|i| {
                let by = Vec3::new(i as f32 * 0.25, 0.0, 0.9);
                lit(&r, view, &cam, by)
            })
        };
        place(&mut scene, id, AWAY);
        look(&mut view, &scene, 2 * SETTLED);
        place(&mut scene, id, stands);
        let landed = [10, 30, 300].map(|n| look(&mut view, &scene, n));
        let always = look(&mut fresh, &scene, 4 * SETTLED);
        let off = landed.map(|row| {
            let each = row.iter().zip(&always).map(|(l, t)| (l / t - 1.0).abs());
            each.fold(0.0, f32::max)
        });
        eprintln!("[surface cache] static {fixed}: {off:?} off {always:?}");
        assert!(off[1] < 0.28 && off[2] < 0.2, "{off:?}");
    }
}

/// What a moving slab stops and brings, where it is this frame: red, over a floor the sun lights.
#[test]
fn gpu_a_moving_thing_stops_light_and_sends_back_its_own_colour() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = empty(0.0);
    solid(
        &mut scene,
        "ground",
        [-10.0, -0.2, -10.0],
        [10.0, 0.0, 10.0],
        WHITE,
    );
    sun(&mut scene, Vec3::new(0.0, -0.5, -1.0));
    let id = solid(
        &mut scene,
        "slab",
        [-1.5, 0.0, -0.1],
        [1.5, 2.0, 0.1],
        [0.9, 0.0, 0.0],
    );
    scene.world.set_static(id, false);
    let cam = at(&mut scene, Vec3::new(0.0, 0.0, 0.8), 8.0);
    let mut view = wide(&r);
    let before = Vec3::new(0.0, 0.0, 0.8);
    let mut tint = |scene: &mut Scene, x: f32| {
        place(scene, id, Vec3::new(x, 1.0, 0.0));
        frames(&mut r, &mut view, scene, &cam, 30);
        taken(&r, &view, &cam, before).0.x
    };
    for _ in 0..4 {
        tint(&mut scene, 0.0);
    }
    let [here, gone, back] = [0.0, 60.0, 0.0].map(|x| tint(&mut scene, x));
    eprintln!("[surface cache] the floor before a slab {here}, gone {gone}, back {back}");
    assert!(here > 0.05 && gone < 0.05 * here, "{here} to {gone}");
    assert!((back / here - 1.0).abs() < 0.1, "{here} and {back}");
}

/// Into new cells all the way: its light neither falls to the ambient nor swings.
#[test]
fn gpu_a_moving_thing_keeps_its_light_from_cell_to_cell() {
    let Some(mut r) = renderer() else {
        return;
    };
    for speed in [2.0, 6.0, 15.0] {
        let mut scene = empty(0.02);
        solid(
            &mut scene,
            "ground",
            [-20.0, -0.2, -5.0],
            [30.0, 0.0, 10.0],
            WHITE,
        );
        solid(
            &mut scene,
            "wall",
            [-20.0, 0.0, 6.0],
            [30.0, 5.0, 6.2],
            WHITE,
        );
        sun(&mut scene, Vec3::new(0.0, -1.0, 1.0));
        let id = solid(&mut scene, "cube", [-0.6; 3], [0.6; 3], WHITE);
        scene.world.set_static(id, false);
        let mut cam = Camera::new(Vec3::new(0.0, 1.0, 4.0), -90.0, 0.0);
        let mut view = wide(&r);
        let mut step = |x: f32, n| {
            place(&mut scene, id, Vec3::new(x, 1.0, 0.0));
            cam.position.x = x;
            frames(&mut r, &mut view, &scene, &cam, n);
            taken(&r, &view, &cam, Vec3::new(x + 0.2, 1.0, 0.6))
        };
        let still = step(-8.0, SETTLED).0.x;
        let run: Vec<_> = (1..=90)
            .map(|i| step(-8.0 + speed * i as f32 / 60.0, 1))
            .collect();
        let share = run.iter().map(|l| l.1).fold(1.0, f32::min);
        let off = (run.iter().map(|l| (l.0.x / still - 1.0).abs())).fold(0.0, f32::max);
        eprintln!("[surface cache] {speed} m/s: {off} off {still} at most, share {share}");
        assert!(share > 0.95, "{speed} m/s: {share}");
        assert!(off < 0.2, "{speed} m/s: {off}");
    }
}
