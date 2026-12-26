//! What SSIL adds beside surfaces it lights otherwise, and by how strongly the cache lights.

use super::*;

fn eye() -> Camera {
    Camera::new(Vec3::new(0.0, 1.5, -2.0), -90.0, -30.0)
}

/// By pixel: what SSIL adds to the picture, over some frames of its noise.
fn added(r: &mut Renderer, scene: &mut Scene) -> Vec<Vec3> {
    let [without, with] = [false, true].map(|on| {
        ssil_on(scene, on);
        let mut view = ssil::view(r);
        frames(r, &mut view, scene, &eye(), SETTLED);
        let mut sum = vec![Vec3::ZERO; (ssil::W * ssil::H) as usize];
        for _ in 0..8 {
            frames(r, &mut view, scene, &eye(), 3);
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
    let plain = added(&mut r, &mut scene);
    page(&mut scene, &["left"]);
    let seamed = added(&mut r, &mut scene);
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
fn gpu_ssil_adds_as_much_as_the_cache_lights() {
    let Some(mut r) = renderer() else {
        return;
    };
    let mut scene = walled().0;
    ssil::set_bounces(&mut scene, 1);
    let [none, quarter, all] = [0.0, 0.25, 1.0].map(|intensity| {
        volume(&mut scene, |v| v.surface_cache.intensity = intensity);
        let light = added(&mut r, &mut scene);
        light.iter().map(|c| c.abs().element_sum()).sum::<f32>()
    });
    eprintln!("[surface cache] SSIL adds {none}, {quarter} and {all} at intensity 0, 0.25 and 1");
    assert_eq!(none, 0.0);
    assert!(all > 0.1, "{all}");
    assert!((quarter / all - 0.25).abs() < 0.05, "{quarter} of {all}");
}
