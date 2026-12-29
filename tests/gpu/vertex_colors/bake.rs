//! The same cube's bounce in a lightmap, on both lightmappers.

use glam::Vec3;
use rusty::components::{LightMode, MaterialAsset};
use rusty::dev::bake::lightmap::bake_scene_lightmaps;
use rusty::dev::bake::report::{read, Kind};
use rusty::edit::authoring::{create_entity, instantiate_asset, material as mat_ops, Primitive};
use rusty::scene::lighting::page::encode::decode_rgbm;
use rusty::scene::lighting::settings::{BakeSettings, Denoiser, Lightmapper};
use rusty::scene::Scene;

/// A floor's whole baked light: the sun reaches it only off the cube's front.
fn bounced(asks: bool, lightmapper: Lightmapper) -> Vec3 {
    let mut scene = Scene::new();
    scene.ambient_intensity = 0.0;
    let reference = format!("{}::Cube", super::cube(true));
    let cube = instantiate_asset(&mut scene, &reference, None, Vec3::ZERO).unwrap();
    let key = mat_ops::keys(&scene.world, cube).remove(0);
    let imported = &scene.materials[&key];
    assert!(!imported.vertex_colors, "an import asks for none");
    let material = MaterialAsset {
        base_color: [1.0; 3],
        vertex_colors: asks,
        ..MaterialAsset::default()
    };
    scene.materials.insert(key, material);
    let floor = create_entity(&mut scene, "Floor", Some(Primitive::Plane));
    let mut t = scene.world.transform_mut(floor).unwrap();
    (t.position, t.scale) = (Vec3::Y * -0.5, Vec3::splat(0.4));
    drop(t);
    for id in [cube, floor] {
        scene.world.set_static(id, true);
    }
    // Level, along -Z.
    let sun = create_entity(&mut scene, "Sun", Some(Primitive::DirectionalLight));
    let mut t = scene.world.transform_mut(sun).unwrap();
    t.rotation = glam::Quat::IDENTITY;
    drop(t);
    scene.world.light_mut(sun).unwrap().mode = LightMode::Baked;
    let dir = crate::temp::dir().join(format!("vertex_colors_{asks}_{}", lightmapper.name()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("level.scene").to_string_lossy().into_owned();
    let settings = BakeSettings {
        lightmapper,
        samples: 64,
        bounces: 1,
        denoiser: Denoiser::None,
        ..BakeSettings::default()
    };
    bake_scene_lightmaps(&mut scene, Some(&path), &settings).unwrap();
    let report = read(&path, Kind::Lightmaps).expect("kept");
    assert_eq!(report["lightmapper"]["ran"], lightmapper.name());
    let page = scene.lightmaps.get(floor).expect("lightmapped").page as usize;
    let page = std::path::Path::new(&scene.lightmaps.pages[page]).with_extension("png");
    let page = image::open(page).unwrap().to_rgba8();
    page.pixels().map(|p| Vec3::from(decode_rgbm(p.0))).sum()
}

#[test]
fn a_lightmap_takes_the_cubes_colours_only_where_its_material_asks() {
    if rusty::render::test_gpu::headless_or_skip(8, 8).is_none() {
        return;
    }
    for lightmapper in [Lightmapper::Cpu, Lightmapper::Gpu] {
        let [plain, asked] = [false, true].map(|asks| bounced(asks, lightmapper));
        eprintln!("[vertex colours] {lightmapper:?}: {plain} alone, {asked} asked for");
        assert!(plain.min_element() > 0.1, "the cube bounces: {plain}");
        // The front's green and blue are 0.4 and 0.1 of its red.
        let ratio = |c: Vec3| c / c.x;
        let near = |got: Vec3, want: Vec3| (ratio(got) - want).abs().max_element() < 0.05;
        let sun = ratio(plain);
        assert!(sun.z > 0.6, "white, under a warm sun: {plain}");
        assert!(near(asked, sun * Vec3::new(1.0, 0.4, 0.1)), "{asked}");
    }
}
