use glam::{Quat, Vec3};

use super::gpu_fixture::{meadow, red, shot, walker};
use crate::gpu::pipelines::plant_sway_tests::Sway;
use crate::motion::gpu_fixture::{render, renderer, scene as yard, view, H, W};
use rusty_components::GrassMask;
use rusty_scene::create::{create_entity, create_live_light, Primitive};
use rusty_scene::Scene;

fn set_strength(scene: &mut Scene, strength: f32) {
    let blade = scene.materials.get_mut("blade").unwrap();
    let name = "plant_sway.strength".to_owned();
    blade.shader_params.insert(name, vec![strength]);
}

#[test]
fn gpu_clumps_take_the_wind_and_stand_still_without_it() {
    let sway = Sway::bake("grass");
    let Some(mut r) = renderer() else { return };
    let (mut scene, _) = meadow(4.0);
    let still = shot(&mut r, &scene, &walker()).0;
    scene.materials.get_mut("blade").unwrap().shader = Some(sway.0.clone());
    let mut at = |scene: &mut Scene, strength, time| {
        set_strength(scene, strength);
        scene.shader_time = time;
        shot(&mut r, scene, &walker()).0
    };
    let calm = [0.0, 0.7].map(|time| at(&mut scene, 0.0, time));
    assert!(calm[0] == still && calm[1] == still, "strength 0");
    let [early, late] = [0.0, 0.7].map(|time| at(&mut scene, 1.0, time));
    let changed = |a: &[u8], b: &[u8]| {
        let pixels = a.chunks(4).zip(b.chunks(4));
        pixels.filter(|(a, b)| a != b).count()
    };
    assert!(changed(&early, &late) > 100, "{}", changed(&early, &late));
    assert!(changed(&early, &still) > 100, "each at its own phase");
}

#[test]
fn gpu_grass_on_a_sliding_ground_moves_as_the_ground_does() {
    let Some(mut r) = renderer() else { return };
    let mut view = view(&r);
    let (mut scene, camera) = yard(true);
    let (from, ground) = meadow(20.0);
    scene.materials.clone_from(&from.materials);
    let mut grown = from.world.entity_document(ground).unwrap();
    grown.id = camera + 100;
    let id = grown.id;
    scene.world.insert_entity(grown);
    let cam = walker();
    let first = render(&mut r, &mut view, &scene, &cam).expect("motion blur on");
    assert!(first.centre().length() < 1e-4, "no history yet");
    let slid = 0.2;
    scene.world.transform_mut(id).unwrap().position.x += slid;
    let moved = render(&mut r, &mut view, &scene, &cam).unwrap();
    let target = view.color_target().unwrap();
    let px = crate::readback::read_texture_rgba8(&r.device, &r.queue, target, W, H);
    let wide = (cam.fov.to_radians() * 0.5).tan() * W as f32 / H as f32;
    let mut blades = 0;
    for (i, p) in (0u32..).zip(px.chunks(4)) {
        let (x, y) = (i % W, i / W);
        if p[0] > 40 && p[0] / 2 > p[1] {
            let expected = slid / (wide * moved.distance(x, y));
            let got = moved.at(x, y);
            assert!(
                (got.x - expected).abs() < 0.1 * expected,
                "{x} {y}: {got} {expected}"
            );
            assert!(got.y.abs() < 1e-3, "{got}");
            blades += 1;
        }
    }
    assert!(blades > 300, "{blades}");
}

#[test]
fn gpu_grass_is_lit_and_shadowed_and_casts_none() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, ground) = meadow(20.0);
    let blade = scene.materials.get_mut("blade").unwrap();
    (blade.emissive, blade.base_color) = ([0.0; 3], [1.0, 0.0, 0.0]);
    let sun = create_live_light(&mut scene, "Sun", Primitive::DirectionalLight);
    scene.world.transform_mut(sun).unwrap().rotation = Quat::from_rotation_x(-1.5);
    let (lit, n) = shot(&mut r, &scene, &walker());
    assert!(red(&lit) > 300, "{}", red(&lit));
    let mut bare = scene;
    let grass = bare.world.grass_renderer(ground).map(|g| g.clone());
    bare.world.set_grass_renderer(ground, None);
    let (_, without) = shot(&mut r, &bare, &walker());
    assert_eq!(n.shadow_draws, without.shadow_draws, "it casts nothing");
    bare.world.set_grass_renderer(ground, grass);
    let roof = create_entity(&mut bare, "Roof", Some(Primitive::Box));
    let mut at = bare.world.transform_mut(roof).unwrap();
    (at.position, at.scale) = (Vec3::Y * 6.0, Vec3::new(60.0, 0.2, 60.0));
    drop(at);
    let (dark, _) = shot(&mut r, &bare, &walker());
    let glow = |px: &[u8]| px.chunks(4).map(|p| u32::from(p[0])).sum::<u32>();
    let (lit, dark) = (glow(&lit), glow(&dark));
    assert!(dark < lit * 3 / 4, "{lit}, under a roof {dark}");
}

#[test]
fn gpu_a_mask_map_and_a_shared_library_mesh_draw() {
    let Some(mut r) = renderer() else { return };
    let (mut scene, ground) = meadow(4.0);
    let file = rusty_test_support::temp::dir().join("grass_half.png");
    let half = image::GrayImage::from_fn(2, 1, |x, _| image::Luma([x as u8 * 255]));
    half.save(&file).unwrap();
    let mut grass = scene.world.grass_renderer_mut(ground).unwrap();
    grass.mask = GrassMask::Texture;
    grass.mask_map = Some(file.to_string_lossy().into_owned().as_str().into());
    grass.mesh = Some("tuft".into());
    drop(grass);
    let none = shot(&mut r, &scene, &walker()).1.grass_clumps;
    assert_eq!(none, 0, "no such mesh yet");
    let tuft = |tall| rusty_components::mesh::MeshData {
        positions: vec![[-0.5, 0.0, 0.0], [0.5, 0.0, 0.0], [0.0, tall, 0.0]],
        indices: vec![0, 1, 2],
        ..Default::default()
    };
    scene.define_mesh("tuft", tuft(1.0)).unwrap();
    let (short, n) = shot(&mut r, &scene, &walker());
    scene.world.grass_renderer_mut(ground).unwrap().mask = GrassMask::None;
    let whole = shot(&mut r, &scene, &walker()).1.grass_clumps;
    scene.world.grass_renderer_mut(ground).unwrap().mask = GrassMask::Texture;
    let half = f64::from(n.grass_clumps) / f64::from(whole);
    assert!((half - 0.5).abs() < 0.1, "{half}");
    scene.define_mesh("tuft", tuft(3.0)).unwrap();
    let (tall, _) = shot(&mut r, &scene, &walker());
    assert!(red(&tall) > red(&short), "a mesh made again is drawn anew");
}
