use std::path::Path;

use glam::Vec3;

use super::super::bake_scene_lightmaps;
use super::super::tests::{quick, scene_path};
use rusty_components::{LightComponent, LightMode, LightType};
use rusty_edit::authoring::{default_light, primitive_mesh_component, Primitive};
use rusty_scene::lighting::MixedLightingMode;
use rusty_scene::Scene;

pub(super) fn add(scene: &mut Scene, name: &str, shape: Primitive, at: Vec3, scale: Vec3) -> u32 {
    let id = scene.add_entity(name.to_string());
    scene.world.set_mesh(id, primitive_mesh_component(shape));
    scene.world.set_static(id, true);
    let mut t = scene.world.transform_mut(id).unwrap();
    (t.position, t.scale) = (at, scale);
    id
}

pub(super) fn lamp(scene: &mut Scene, at: Vec3, mode: LightMode) -> u32 {
    let id = scene.add_entity("Lamp".to_string());
    scene.world.transform_mut(id).unwrap().position = at;
    let light = LightComponent {
        light_type: LightType::Point,
        mode,
        cast_shadows: true,
        range: 8.0,
        ..default_light()
    };
    scene.world.set_light(id, Some(light));
    id
}

/// `a.scene` holds a lamp over the floor, and a wall between when `walled`; `b.scene`, joined
/// beside it, holds the floor.
pub(super) fn two_scenes(name: &str, walled: bool) -> (Scene, u32, u32) {
    let mut scene = Scene::new();
    lamp(&mut scene, Vec3::Y * 3.0, LightMode::Baked);
    if walled {
        add(
            &mut scene,
            "Wall",
            Primitive::Box,
            Vec3::Y * 1.5,
            Vec3::new(3.0, 0.2, 3.0),
        );
    }
    let settings = scene.settings();
    let floor = add(&mut scene, "Floor", Primitive::Plane, Vec3::ZERO, Vec3::ONE);
    let (a, b) = (
        scene_path(&format!("{name}_a")),
        scene_path(&format!("{name}_b")),
    );
    let handle = scene.join_loaded(Some(a), b, settings, &[floor], Default::default());
    (scene, floor, handle)
}

fn light_on(page: &str) -> f32 {
    let png = Path::new(page).with_extension("png");
    let image = image::open(png).unwrap().to_rgba8();
    let decode = rusty_scene::lighting::page::encode::decode_rgbm;
    image
        .pixels()
        .map(|p| decode(p.0).element_sum())
        .sum::<f32>()
}

#[test]
fn a_bake_writes_each_loaded_scene_s_pages_beside_its_own_file() {
    let (mut scene, floor, b) = two_scenes("each", true);
    let a = scene.loaded.path_of(0).unwrap().to_string();
    assert_eq!(bake_scene_lightmaps(&mut scene, Some(&a), &quick()), Ok(2));
    let own = scene.scene_lightmaps(Some(b));
    let b_path = scene.loaded.path_of(b).unwrap().to_string();
    assert!(
        own.pages
            .iter()
            .all(|p| p.starts_with(&format!("{b_path}.lightmaps"))),
        "{own:?}"
    );
    assert_eq!(
        own.get(floor).map(|e| e.page),
        Some(0),
        "b's file counts from 0"
    );
    let base = scene.scene_lightmaps(Some(0));
    assert!(base
        .pages
        .iter()
        .all(|p| p.starts_with(&format!("{a}.lightmaps"))));
    assert!(base.get(floor).is_none(), "the floor is b's alone");
    let page = scene.lightmaps.get(floor).unwrap().page as usize;
    assert_eq!(scene.lightmaps.part_of_page(page as u32), Some(b));
}

/// The floor's light, the wall in the same scene: what a bake of one scene gives.
fn one_scene() -> f32 {
    let mut scene = Scene::new();
    lamp(&mut scene, Vec3::Y * 3.0, LightMode::Baked);
    add(
        &mut scene,
        "Wall",
        Primitive::Box,
        Vec3::Y * 1.5,
        Vec3::new(3.0, 0.2, 3.0),
    );
    let floor = add(&mut scene, "Floor", Primitive::Plane, Vec3::ZERO, Vec3::ONE);
    bake_scene_lightmaps(&mut scene, Some(&scene_path("one")), &quick()).unwrap();
    let page = scene.lightmaps.get(floor).unwrap().page as usize;
    light_on(&scene.lightmaps.pages[page])
}

#[test]
fn a_wall_in_one_scene_shadows_a_floor_in_the_other() {
    let bake = |walled| {
        let (mut scene, floor, _) = two_scenes(if walled { "wall" } else { "open" }, walled);
        let a = scene.loaded.path_of(0).unwrap().to_string();
        bake_scene_lightmaps(&mut scene, Some(&a), &quick()).unwrap();
        let page = scene.lightmaps.get(floor).unwrap().page as usize;
        light_on(&scene.lightmaps.pages[page])
    };
    let (open, walled) = (bake(false), bake(true));
    assert!(walled < open, "the wall's shadow: {walled} under {open}");
    assert_eq!(
        walled,
        one_scene(),
        "as if the wall were the floor's own scene's"
    );
}

#[test]
fn two_overlapping_mixed_lights_across_a_border_take_two_channels() {
    let (mut scene, _, b) = two_scenes("channels", false);
    scene.lighting_settings.mixed_lighting_mode = MixedLightingMode::Shadowmask;
    let near = lamp(&mut scene, Vec3::new(-1.0, 2.0, 0.0), LightMode::Mixed);
    let far = lamp(&mut scene, Vec3::new(1.0, 2.0, 0.0), LightMode::Mixed);
    scene.loaded.tag(far, b);
    let a = scene.loaded.path_of(0).unwrap().to_string();
    bake_scene_lightmaps(&mut scene, Some(&a), &quick()).unwrap();
    let (cn, cf) = (
        scene.lightmaps.mask_channel(near),
        scene.lightmaps.mask_channel(far),
    );
    assert!(cn.is_some() && cf.is_some() && cn != cf, "{cn:?} {cf:?}");
    assert_eq!(
        scene.scene_lightmaps(Some(b)).mask_channel(far),
        cf,
        "b's file keeps it"
    );
    assert_eq!(scene.scene_lightmaps(Some(0)).mask_channel(far), None);
}
