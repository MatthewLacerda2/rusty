//! Which glows are aimed at: those a ray can meet.

use super::*;
use crate::postfx::effects::surface_cache::lamps::{glows, Lamp};
use rusty_components::{LightMode, MaterialAsset, MaterialComponent, RenderMode, ShadowCasting};

/// The moving ones on `movers`.
fn listed(r: &mut Renderer, scene: &Scene, movers: u32) -> Vec<Lamp> {
    r.extract_scene(scene);
    let drawn = r.retained.scene(scene.id()).unwrap();
    glows(scene, (drawn, &r.retained.records), movers)
}

/// Of one glow, a metre from each other.
fn row(names: &[&str]) -> (Scene, Vec<u32>) {
    let mut scene = dark();
    let ids = names.iter().enumerate().map(|(i, name)| {
        let at = (Vec3::new(i as f32, 1.0, 0.0), Vec3::splat(0.2));
        let id = ssil::block(&mut scene, name, at, BLACK);
        scene.materials.get_mut(*name).unwrap().emissive = [4.0; 3];
        id
    });
    let ids = ids.collect();
    (scene, ids)
}

#[test]
fn gpu_only_a_glow_a_ray_can_meet_is_aimed_at() {
    let Some(mut r) = renderer() else {
        return;
    };
    let names = [
        "bulb", "tube", "grate", "lamp", "bush", "mover", "layer", "hull",
    ];
    let (mut scene, ids) = row(&names);
    scene.materials.get_mut("tube").unwrap().render_mode = RenderMode::Transparent;
    scene.materials.get_mut("grate").unwrap().render_mode = RenderMode::Cutout;
    let light = ssil::point(1.0, LightMode::Realtime);
    scene.world.set_light(ids[3], Some(light));
    scene.world.mesh_mut(ids[4]).unwrap().ray_mesh = Some("Sphere".into());
    scene.world.set_static(ids[5], false);
    scene.world.set_layer(ids[6], 5);
    scene.world.mesh_mut(ids[7]).unwrap().cast_shadows = ShadowCasting::ShadowsOnly;
    let cam = scene.find_entity_by_name("Camera").unwrap();
    scene.world.camera_mut(cam).unwrap().culling_mask = !(1 << 5);
    let at = listed(&mut r, &scene, u32::MAX);
    let at: Vec<usize> = at
        .iter()
        .map(|g| g.light.position[0].round() as usize)
        .collect();
    assert_eq!(at, [0, 5], "of {names:?}");
}

#[test]
fn gpu_a_bulb_in_a_brighter_clear_pane_is_aimed_at_for_its_own_glow() {
    let Some(mut r) = renderer() else {
        return;
    };
    let (mut scene, ids) = row(&["bulb"]);
    let glass = MaterialAsset {
        render_mode: RenderMode::Transparent,
        emissive: [40.0; 3],
        ..MaterialAsset::default()
    };
    scene.materials.insert("glass".into(), glass);
    let mut slots = MaterialComponent::new("bulb");
    slots.materials = ["bulb", "glass"].map(String::from).to_vec();
    scene.world.set_material(ids[0], Some(slots));
    let mut mesh = scene.world.mesh_mut(ids[0]).unwrap();
    let end = mesh.indices.len() as u32;
    mesh.ranges = vec![0..6, 6..end];
    mesh.vertices_mut();
    drop(mesh);
    let colors: Vec<_> = listed(&mut r, &scene, u32::MAX)
        .iter()
        .map(|g| g.light.color)
        .collect();
    assert_eq!(colors, [[4.0; 3]]);
}
