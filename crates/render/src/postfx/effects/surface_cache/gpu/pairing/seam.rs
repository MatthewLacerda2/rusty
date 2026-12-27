//! What SSIL adds beside surfaces it lights otherwise, and by how strongly the cache lights.

use super::*;

fn eye() -> Camera {
    Camera::new(Vec3::new(0.0, 1.5, -2.0), -90.0, -30.0)
}

/// By pixel: what SSIL adds to the picture, over some frames of its noise.
fn added(r: &mut Renderer, scene: &mut Scene, eye: &Camera) -> Vec<Vec3> {
    let [without, with] = [false, true].map(|on| {
        ssil_on(scene, on);
        let mut view = ssil::view(r);
        frames(r, &mut view, scene, eye, SETTLED);
        let mut sum = vec![Vec3::ZERO; (ssil::W * ssil::H) as usize];
        for _ in 0..8 {
            frames(r, &mut view, scene, eye, 3);
            for (sum, c) in sum.iter_mut().zip(drawn(r, &view)) {
                *sum += c / 8.0;
            }
        }
        sum
    });
    with.iter().zip(without).map(|(a, b)| *a - b).collect()
}

/// Its red along a line of floor by the wall, `x` metres off the seam.
fn beside(light: &[Vec3], x: f32) -> f32 {
    let row = |i: i32| at(light, &eye(), Vec3::new(x, 0.0, -5.5 + 0.08 * i as f32)).x;
    (0..8).map(row).sum::<f32>() / 8.0
}

/// Two tiles by a sunlit wall, flush at x = 0.
fn tiles() -> Scene {
    let mut scene = walled().0;
    let floor = scene.find_entity_by_name("floor").unwrap();
    scene.world.transform_mut(floor).unwrap().position.y = -1.0;
    for (name, x) in [("left", -5.0), ("right", 5.0)] {
        let tile = (Vec3::new(x, -0.05, -10.0), Vec3::new(10.0, 0.1, 30.0));
        ssil::block(&mut scene, name, tile, [0.9; 3]);
    }
    ssil::set_bounces(&mut scene, 1);
    scene
}

#[test]
fn gpu_a_cached_floor_shows_no_strip_beside_a_lightmapped_one() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = tiles();
    let plain = added(&mut r, &mut scene, &eye());
    page(&mut scene, &["left"]);
    let seamed = added(&mut r, &mut scene, &eye());
    let whole = beside(&seamed, -0.6);
    assert!(whole > 0.01, "{whole}");
    for x in [0.08, 0.15, 0.25, 0.4, 0.6] {
        let [alone, by] = [&plain, &seamed].map(|light| beside(light, x) / whole);
        eprintln!("[surface cache] {x} m off a lightmapped tile, of SSIL's light on it: {by}, {alone} with none there");
        assert!((by - alone).abs() < 0.01, "{x} m: {by}, not {alone}");
    }
    let edge = beside(&seamed, -0.08) / whole;
    assert!(edge > 0.8, "the lightmapped tile keeps its own: {edge}");
}

#[test]
fn gpu_a_small_prop_on_a_lightmapped_floor_is_not_lit_twice() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mid = Vec3::new(0.3, 0.02, -5.6);
    let close = Camera::new(Vec3::new(0.3, 0.6, -5.0), -90.0, -25.0);
    // The least and most of SSIL's red on a square, `half` to a side of its middle.
    let over = |light: &[Vec3], mid: Vec3, half: f32| {
        let step = |i: i32| (i as f32 / 4.0 - 1.0) * half;
        let red = |i| {
            at(
                light,
                &close,
                mid + Vec3::new(step(i % 9), 0.0, step(i / 9)),
            )
            .x
        };
        (0..81)
            .map(red)
            .fold((f32::MAX, f32::MIN), |(lo, hi), x| (lo.min(x), hi.max(x)))
    };
    let mut scene = tiles();
    page(&mut scene, &["left", "right"]);
    let bare = added(&mut r, &mut scene, &close);
    let whole = over(&bare, mid, 0.02).0;
    assert!(whole > 0.05, "{whole}");
    for size in [0.06, 0.1, 0.16] {
        let mut scene = tiles();
        let book = (mid - Vec3::Y * 0.01, Vec3::new(size, 0.02, size));
        ssil::block(&mut scene, "book", book, [0.9; 3]);
        page(&mut scene, &["left", "right"]);
        let light = added(&mut r, &mut scene, &close);
        let (least, most) = over(&light, mid, size * 0.5 - 0.015);
        let by = mid + Vec3::new(size * 0.5 + 0.03, -0.02, 0.0);
        let [floor, open] = [&light, &bare].map(|light| over(light, by, 0.01));
        eprintln!("[surface cache] a {size} m prop on a lightmapped floor SSIL lights by {whole}: {least} to {most} on it; {floor:?} beside it, {open:?} with none there");
        assert!(
            least.abs().max(most) < 0.5 * whole,
            "{size} m: {least} to {most}"
        );
        assert!(
            floor.0 > 0.7 * open.0 && floor.1 < 1.15 * open.1,
            "{size} m: {floor:?}, not {open:?}"
        );
    }
}

#[test]
fn gpu_ssil_adds_as_much_as_the_cache_lights() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = walled().0;
    ssil::set_bounces(&mut scene, 1);
    let [none, quarter, all] = [0.0, 0.25, 1.0].map(|intensity| {
        volume(&mut scene, |v| v.surface_cache.intensity = intensity);
        let light = added(&mut r, &mut scene, &eye());
        light.iter().map(|c| c.abs().element_sum()).sum::<f32>()
    });
    eprintln!("[surface cache] SSIL adds {none}, {quarter} and {all} at intensity 0, 0.25 and 1");
    assert_eq!(none, 0.0);
    assert!(all > 0.1, "{all}");
    assert!((quarter / all - 0.25).abs() < 0.05, "{quarter} of {all}");
}
