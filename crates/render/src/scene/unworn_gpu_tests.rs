use super::super::fixture::{frame, yard, RES};
use rusty_components::{MaterialAsset, MaterialComponent};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::Scene;

/// A box as a placed model's part wears it: read from `model`, its slot named `name`.
fn part(scene: &mut Scene, model: &str, name: &str) {
    let id = create_entity(scene, "Part", Some(Primitive::Box));
    scene.world.mesh_mut(id).unwrap().asset_ref = Some(format!("{model}::Cube"));
    let worn = MaterialComponent::new(name.to_string());
    scene.world.set_material(id, Some(worn));
}

fn warnings_of(model: &str) -> usize {
    let logged = rusty_test_support::logs::take();
    logged.iter().filter(|m| m.contains(model)).count()
}

#[test]
fn gpu_a_name_no_material_has_is_warned_of_once_for_many_copies() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    rusty_test_support::logs::init();
    let mut scene = yard(0);
    for _ in 0..3 {
        part(&mut scene, "unworn.glb", "tw_steel");
    }
    frame(&mut r, &scene);
    assert_eq!(warnings_of("unworn.glb"), 1);
    part(&mut scene, "unworn.glb", "tw_steel");
    frame(&mut r, &scene);
    assert_eq!(warnings_of("unworn.glb"), 0, "already said");
}

#[test]
fn gpu_a_name_defined_before_the_first_frame_is_not_warned_of() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    rusty_test_support::logs::init();
    let mut scene = yard(0);
    part(&mut scene, "worn.glb", "tw_steel");
    let steel = MaterialAsset::default();
    scene.materials.insert("tw_steel".into(), steel);
    frame(&mut r, &scene);
    assert_eq!(warnings_of("worn.glb"), 0);
}

#[test]
fn gpu_a_material_defined_after_the_first_frame_is_worn_from_then_on() {
    let Some(mut r) = crate::test_gpu::headless_or_skip(RES, RES) else {
        return;
    };
    let mut scene = yard(0);
    part(&mut scene, "later.glb", "tw_steel");
    let id = *scene.world.ids().last().unwrap();
    scene.world.transform_mut(id).unwrap().position = glam::Vec3::new(0.0, 0.5, -1.0);
    let (before, _) = frame(&mut r, &scene);
    let red = MaterialAsset {
        base_color: [1.0, 0.0, 0.0],
        ..MaterialAsset::default()
    };
    scene.materials.insert("tw_steel".into(), red);
    let (after, _) = frame(&mut r, &scene);
    assert_ne!(before, after);
}
