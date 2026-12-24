//! A clump against the ground it stands on.

use glam::Vec3;

use super::gpu_fixture::{grey, leaning, shot, walker};
use crate::motion::gpu_fixture::renderer;
use crate::Renderer;
use rusty_scene::lighting::lightmap_set::LightmapEntry;
use rusty_scene::{Camera, Scene};

/// The mean brightness of the picture's bottom left and right, both all field.
fn sides(r: &mut Renderer, scene: &Scene) -> [f32; 2] {
    let (px, _) = shot(r, scene, &walker());
    let w = crate::motion::gpu_fixture::W as usize;
    let mean = |from: usize, to: usize| {
        let rows = px.chunks(w * 4).skip(px.len() / (w * 8));
        let texels = rows.flat_map(|row| row[from * 4..to * 4].chunks(4));
        let (sum, n) = texels.fold((0.0, 0.0), |(s, n), p| (s + f32::from(p[1]), n + 1.0));
        sum / n
    };
    [mean(0, w / 3), mean(w * 2 / 3, w)]
}

fn bare(scene: &mut Scene, ground: u32) {
    scene.world.grass_renderer_mut(ground).unwrap().density = 0.0;
}

#[test]
fn gpu_grass_is_as_bright_as_its_ground_in_the_sun_and_in_a_shade() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, ground) = grey(10.0);
    leaning(&mut scene, ground);
    let grown = sides(&mut r, &scene);
    bare(&mut scene, ground);
    let soil = sides(&mut r, &scene);
    assert!(
        soil[0] > soil[1] * 1.5 && soil[0] < 220.0,
        "one side is shaded: {soil:?}"
    );
    for (g, s) in grown.into_iter().zip(soil) {
        assert!((g - s).abs() < 0.08 * s, "grown {grown:?}, bare {soil:?}");
    }
}

#[test]
fn gpu_grass_takes_the_lightmap_of_its_ground() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, ground) = grey(30.0);
    let mut mesh = scene.world.mesh_mut(ground).unwrap();
    for v in mesh.vertices_mut() {
        v.lightmap_uv = [v.position[0] / 40.0 + 0.5, v.position[2] / 40.0 + 0.5];
    }
    drop(mesh);
    for light in scene.world.ids_with_light() {
        scene.world.set_active(light, false);
    }
    let file = rusty_test_support::temp::dir().join("grass_lightmap.png");
    // Dark to the left, bright to the right.
    let texel = |x, _| image::Rgba([if x < 8 { 30 } else { 60 }; 4]);
    image::RgbaImage::from_fn(16, 16, texel)
        .save(&file)
        .unwrap();
    scene.lightmaps.pages = vec![file.to_string_lossy().into_owned()];
    scene.lightmaps.insert(LightmapEntry {
        entity: ground,
        page: 0,
        scale_offset: [1.0, 1.0, 0.0, 0.0],
    });
    let grown = sides(&mut r, &scene);
    bare(&mut scene, ground);
    let soil = sides(&mut r, &scene);
    assert!(soil[1] > soil[0] * 1.5, "the page lights it: {soil:?}");
    for (g, s) in grown.into_iter().zip(soil) {
        assert!((g - s).abs() < 0.08 * s, "grown {grown:?}, bare {soil:?}");
    }
}

#[test]
fn gpu_a_clump_is_its_grounds_colour_at_the_root_and_where_the_grass_ends() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, ground) = grey(8.0);
    scene.materials.get_mut("soil").unwrap().base_color = [0.0, 0.4, 0.0];
    scene.materials.get_mut("blade").unwrap().base_color = [0.4, 0.0, 0.0];
    let mut grass = scene.world.grass_renderer_mut(ground).unwrap();
    (grass.size, grass.size_variation) = (2.0, 0.0);
    drop(grass);
    // Level with the middle of what stands above the ground, half of it over the horizon.
    let level = Camera::new(Vec3::new(-10.0, 0.5, 22.5), -90.0, 0.0);
    let mut redness = |scene: &Scene| {
        let (px, _) = shot(&mut r, scene, &level);
        [&px[..px.len() / 2], &px[px.len() / 2..]]
            .map(|half| half.chunks(4).filter(|p| p[0] > p[1]).count())
    };
    let [tips, roots] = redness(&scene);
    assert!(
        tips > 100 && roots < tips / 10,
        "{tips} over, {roots} under"
    );
    scene
        .world
        .grass_renderer_mut(ground)
        .unwrap()
        .draw_distance = 2.9;
    let [ends, _] = redness(&scene);
    assert!(ends < tips / 5, "{ends} of {tips}");
    let grown = r.grass.grown;
    scene.materials.get_mut("soil").unwrap().base_color = [0.0, 0.0, 0.4];
    shot(&mut r, &scene, &level);
    assert!(r.grass.grown > grown, "its colour follows the ground's");
}
