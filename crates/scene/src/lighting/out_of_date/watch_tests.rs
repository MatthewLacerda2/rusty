use glam::Vec3;

use super::{BakedInputs, ChangeKind, Watch};
use crate::create::default_light;
use crate::test_levels::block;
use crate::Scene;
use rusty_components::{LightComponent, LightMode, LightType, MaterialAsset, MaterialComponent};

/// A static floor wearing material `stone`, a dynamic crate, a baked lamp, and a bake of it.
pub(super) fn baked() -> (Scene, [u32; 3]) {
    let mut scene = Scene::new();
    let floor = block(
        &mut scene,
        "Floor",
        Vec3::new(-4.0, -1.0, -4.0),
        Vec3::new(4.0, 0.0, 4.0),
    );
    scene
        .materials
        .insert("stone".into(), MaterialAsset::default());
    scene
        .world
        .set_material(floor, Some(MaterialComponent::new("stone")));
    let crate_ = block(&mut scene, "Crate", Vec3::ZERO, Vec3::ONE);
    scene.world.set_static(crate_, false);
    let lamp = scene.add_entity("Lamp".to_string());
    let light = LightComponent {
        light_type: LightType::Point,
        mode: LightMode::Baked,
        range: 5.0,
        ..default_light()
    };
    scene.world.set_light(lamp, Some(light));
    bake(&mut scene);
    (scene, [floor, crate_, lamp])
}

pub(super) fn bake(scene: &mut Scene) {
    let inputs = BakedInputs::of(scene, &scene.lighting_settings.lightmaps);
    scene.lightmaps.inputs = inputs;
}

thread_local! {
    static WATCH: Watch = Watch::default();
}

/// The kept watch's answer, held equal to a look from scratch.
pub(super) fn whats(scene: &Scene) -> Vec<(ChangeKind, String, String)> {
    let report = WATCH.with(|w| w.out_of_date(scene));
    assert_eq!(report, scene.lighting_out_of_date(), "kept equals fresh");
    let rows = report.changes.into_iter();
    rows.map(|c| (c.kind, c.name, c.what)).collect()
}

pub(super) fn row(kind: ChangeKind, name: &str, what: &str) -> (ChangeKind, String, String) {
    (kind, name.into(), what.into())
}

#[test]
fn a_fresh_bake_and_a_scene_never_baked_are_up_to_date() {
    let (scene, _) = baked();
    assert!(whats(&scene).is_empty());
    let mut never = Scene::new();
    block(&mut never, "Wall", Vec3::ZERO, Vec3::ONE);
    assert!(
        never.lighting_out_of_date().is_empty(),
        "no bake recorded inputs"
    );
}

#[test]
fn a_moved_static_mesh_reports_out_of_date_and_moving_it_back_clears_it() {
    let (mut scene, [floor, ..]) = baked();
    scene.world.transform_mut(floor).unwrap().position.x += 1.0;
    assert_eq!(whats(&scene), [row(ChangeKind::Mesh, "Floor", "moved")]);
    scene.world.transform_mut(floor).unwrap().position.x -= 1.0;
    assert!(whats(&scene).is_empty(), "back where it was baked");
}

#[test]
fn a_changed_baked_light_reports_out_of_date() {
    let (mut scene, [.., lamp]) = baked();
    scene.world.light_mut(lamp).unwrap().intensity *= 2.0;
    assert_eq!(whats(&scene), [row(ChangeKind::Light, "Lamp", "changed")]);
    scene.world.light_mut(lamp).unwrap().mode = LightMode::Realtime;
    let gone = row(ChangeKind::Light, "Lamp", "removed");
    assert_eq!(whats(&scene), [gone], "a Realtime light leaves the bake");
}

#[test]
fn a_changed_setting_reports_its_old_and_new_value() {
    let (mut scene, _) = baked();
    scene.lighting_settings.lightmaps.texels_per_unit = 12.0;
    let row = row(ChangeKind::Setting, "texelsPerUnit", "8 → 12");
    assert_eq!(whats(&scene), [row]);
    let line = scene.lighting_out_of_date().line("shop.scene").unwrap();
    assert_eq!(
        line,
        "shop.scene: lighting is out of date (texelsPerUnit 8 → 12); run Lighting.Generate()"
    );
}

#[test]
fn the_environment_and_an_added_mesh_report_out_of_date() {
    let (mut scene, _) = baked();
    scene.ambient_intensity += 0.5;
    block(&mut scene, "Pillar", Vec3::ZERO, Vec3::ONE);
    let rows = whats(&scene);
    assert!(
        rows.contains(&row(ChangeKind::Mesh, "Pillar", "added")),
        "{rows:?}"
    );
    let env = row(ChangeKind::Environment, "environment", "changed");
    assert!(rows.contains(&env), "{rows:?}");
}

#[test]
fn the_skybox_look_is_the_bakes_only_while_a_panorama_lights() {
    let (mut scene, _) = baked();
    let changed = vec![row(ChangeKind::Environment, "environment", "changed")];
    scene.skybox.rotation = 90.0;
    assert_eq!(whats(&scene), [], "the procedural sky reads none of it");
    scene.skybox = Default::default();
    scene.skybox_path = "no/such/sky.hdr".into();
    bake(&mut scene);
    let looks: [fn(&mut crate::SkyboxSettings); 3] = [
        |s| s.exposure = 2.0,
        |s| s.rotation = 90.0,
        |s| s.tint = Vec3::X,
    ];
    for look in looks {
        scene.skybox = Default::default();
        assert_eq!(whats(&scene), []);
        look(&mut scene.skybox);
        assert_eq!(whats(&scene), changed);
    }
    scene.ambient.mode = crate::AmbientMode::Color;
    bake(&mut scene);
    scene.skybox.exposure = 7.0;
    assert_eq!(whats(&scene), [], "a flat ambient takes no light from it");
}

#[test]
fn a_moved_dynamic_object_or_a_renamed_material_does_not() {
    let (mut scene, [floor, crate_, _]) = baked();
    scene.world.transform_mut(crate_).unwrap().position.y += 3.0;
    let stone = scene.materials.remove("stone").unwrap();
    scene.materials.insert("granite".into(), stone);
    scene
        .world
        .set_material(floor, Some(MaterialComponent::new("granite")));
    assert!(whats(&scene).is_empty(), "{:?}", whats(&scene));
}

#[test]
fn a_recoloured_material_reports_its_mesh_changed() {
    let (mut scene, _) = baked();
    scene.materials.get_mut("stone").unwrap().base_color = [1.0, 0.0, 0.0];
    assert_eq!(whats(&scene), [row(ChangeKind::Mesh, "Floor", "changed")]);
}

#[test]
fn the_console_hears_each_answer_once() {
    let (mut scene, [floor, ..]) = baked();
    let watch = Watch::default();
    let quiet = rusty_test_support::logs::during(|| watch.say(&scene, Some("a/shop.scene")));
    assert!(quiet.is_empty(), "up to date: {quiet:?}");
    scene.world.transform_mut(floor).unwrap().position.z += 2.0;
    let said = rusty_test_support::logs::during(|| {
        (0..3).for_each(|_| watch.say(&scene, Some("a/shop.scene")));
    });
    assert_eq!(said.len(), 1, "once, not every frame: {said:?}");
    assert!(said[0].contains("shop.scene: lighting is out of date (1 static mesh moved)"));
}

#[test]
fn a_deleted_static_mesh_reports_removed_until_the_next_bake() {
    let (mut scene, [floor, ..]) = baked();
    assert!(whats(&scene).is_empty());
    scene.world.despawn(floor);
    let gone = row(ChangeKind::Mesh, &format!("#{floor}"), "removed");
    assert_eq!(whats(&scene), [gone], "a deleted entity has no name left");
    bake(&mut scene);
    assert!(
        whats(&scene).is_empty(),
        "a rebake records the scene as it is"
    );
}
