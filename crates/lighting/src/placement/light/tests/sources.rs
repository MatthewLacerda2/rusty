//! What says where actors are, so that open air far from it thins.

use super::far::plane;
use super::*;
use rusty_components::{MaterialAsset, MaterialComponent, RenderMode};
use rusty_scene::create::{create_entity, Primitive};

#[test]
fn a_collider_as_wide_as_the_plain_says_nothing_of_where_actors_are() {
    assert_eq!(actors(&[plane(9000.0, true)]), []);
    assert_eq!(actors(&[plane(9000.0, false)]), []);
    assert_eq!(actors(&[plane(250.0, true)]).len(), 1);
    // A ring of road 1 km across covers little of its box.
    let road: Vec<Solid> = (0..4)
        .map(|i| {
            let mut s = Solid::cuboid(
                Vec3::new(-500.0, -0.2, -505.0),
                Vec3::new(500.0, 0.0, -495.0),
            );
            let turn = glam::Quat::from_rotation_y(i as f32 * std::f32::consts::FRAC_PI_2);
            s.vertices.iter_mut().for_each(|v| *v = turn * *v);
            s
        })
        .collect();
    assert_eq!(actors(&road).len(), 4);
    // One closed mesh: its top and bottom are the same ground.
    let mut ring = road[0].clone();
    for part in &road[1..] {
        let base = ring.vertices.len() as u32;
        ring.vertices.extend(&part.vertices);
        let moved = part.triangles.iter().map(|t| t.map(|i| i + base));
        ring.triangles.extend(moved);
    }
    assert_eq!(actors(&[ring]).len(), 1);
}

/// A walked 300 m ground.
fn walked(actor: bool) -> usize {
    let mut scene = Scene::new();
    add(&mut scene, [-150.0, -1.0, -150.0], [150.0, 0.0, 150.0]);
    add(&mut scene, [-20.0, 0.0, 5.0], [20.0, 1.0, 5.3]);
    if actor {
        let id = scene.add_entity("Player".to_string());
        scene
            .world
            .set_character_controller(id, Some(Default::default()));
    }
    let mut floor = survey(&scene, None, 0.5).expect("a floor");
    floor.walked = true;
    plan_light_probes(&scene, &layout(&scene), Some(&floor), SPACING, &[]).len()
}

#[test]
fn a_navmesh_over_a_wide_ground_counts_only_with_an_actor_to_walk_it() {
    let (empty, peopled) = (walked(false), walked(true));
    assert!(empty * 3 < peopled, "{empty} {peopled}");
}

#[test]
fn an_actor_off_the_navmesh_keeps_the_probes_round_it() {
    let mut scene = Scene::new();
    add(&mut scene, [-150.0, -1.0, -150.0], [150.0, 0.0, 150.0]);
    add(&mut scene, [-20.0, 0.0, 5.0], [20.0, 1.0, 5.3]);
    let layout = layout(&scene);
    let by = |scene: &Scene| {
        let probes = plan_light_probes(scene, &layout, None, SPACING, &[]);
        let near = |p: &&Vec3| (p.x - 100.0).abs() < 16.0 && (p.z - 100.0).abs() < 16.0;
        probes.iter().filter(near).count()
    };
    let without = by(&scene);
    let id = scene.add_entity("Bot".to_string());
    scene
        .world
        .set_character_controller(id, Some(Default::default()));
    if let Some(mut t) = scene.world.transform_mut(id) {
        t.position = Vec3::new(100.0, 1.0, 100.0);
    }
    let with = by(&scene);
    assert!(without * 2 < with, "{without} {with}");
}

/// A walked 300 m ground under water an actor wades, the actor far from its middle.
#[test]
fn water_an_actor_wades_keeps_its_probes() {
    let by = |depth: f32| {
        let mut scene = Scene::new();
        add(&mut scene, [-150.0, -1.0, -150.0], [150.0, 0.0, 150.0]);
        add(&mut scene, [-20.0, 0.0, 5.0], [20.0, 1.0, 5.3]);
        let id = scene.add_entity("Player".to_string());
        scene
            .world
            .set_character_controller(id, Some(Default::default()));
        let layout = layout(&scene);
        flood(&mut scene, depth);
        let mut floor = survey(&scene, None, 0.5).expect("a floor");
        floor.walked = true;
        let probes = plan_light_probes(&scene, &layout, Some(&floor), SPACING, &[]);
        probes.iter().filter(|p| p.x > 60.0 && p.z > 60.0).count()
    };
    let (dry, waded) = (by(-5.0), by(0.5));
    // Coarse ones, with none stood on; thinned, under a tenth of these.
    assert!(waded * 10 > dry, "{dry} {waded}");
}

/// Transparent water over the whole ground, `depth` above it.
fn flood(scene: &mut Scene, depth: f32) {
    let water = create_entity(scene, "Water", Some(Primitive::Plane));
    scene.world.set_static(water, true);
    scene.world.set_collider(water, None);
    if let Some(mut t) = scene.world.transform_mut(water) {
        t.position = Vec3::new(0.0, depth, 0.0);
        t.scale = Vec3::new(20.0, 1.0, 20.0);
    }
    let look = MaterialAsset {
        render_mode: RenderMode::Transparent,
        ..MaterialAsset::default()
    };
    scene.materials.insert("water".into(), look);
    let material = Some(MaterialComponent::new("water"));
    scene.world.set_material(water, material);
}
