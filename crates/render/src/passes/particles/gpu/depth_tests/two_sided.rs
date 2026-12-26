//! `Static` against two-sided surfaces: a bounce leaves them, from either side, and leaving
//! one hides nothing further along the step.

use glam::{Quat, Vec3};

use super::{block, falling, rig, Rig};
use rusty_components::particle::{CollisionSource, ParticleEmitterComponent};
use rusty_components::CollisionResponse::Bounce;
use rusty_components::{MaterialAsset, MaterialComponent, RenderFace};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::{Camera, Scene};

fn traced(direction: Vec3, gravity: f32) -> ParticleEmitterComponent {
    ParticleEmitterComponent {
        collision_source: CollisionSource::Static,
        direction,
        gravity: Vec3::new(0.0, gravity, 0.0),
        ..falling(Bounce, 0.8)
    }
}

/// Every mesh `Static` and two-sided, the camera looking away.
fn two_sided(mut r: Rig) -> Rig {
    let both = MaterialAsset {
        render_face: RenderFace::Both,
        ..Default::default()
    };
    r.scene.materials.insert("both".into(), both);
    for id in r.scene.world.ids_with_mesh() {
        r.scene.world.set_static(id, true);
        let worn = MaterialComponent::new("both".to_string());
        r.scene.world.set_material(id, Some(worn));
    }
    r.camera = Camera::new(Vec3::new(0.0, 4.0, 8.0), 90.0, 0.0);
    r
}

#[test]
fn gpu_a_particle_dropped_on_a_two_sided_floor_bounces() {
    let e = traced(Vec3::NEG_Y, -9.8);
    let at = Vec3::new(0.0, 2.0, 0.0);
    let Some(mut r) = rig(e, at, Quat::IDENTITY).map(two_sided) else {
        return;
    };
    let (low, up) = r.run(70);
    assert!(low > -0.001 && up > 3.0, "low {low}, up {up}");
    let mut high = f32::MIN;
    for _ in 0..30 {
        r.run(1);
        high = high.max(r.particle().1.y);
    }
    assert!(high > 0.5, "it rises again: {high}");
}

#[test]
fn gpu_a_particle_bounced_off_a_two_sided_underside_keeps_going_down() {
    // The floor's underside is y = -1.
    let e = traced(Vec3::Y, 0.0);
    let at = Vec3::new(0.0, -2.0, 0.0);
    let Some(mut r) = rig(e, at, Quat::IDENTITY).map(two_sided) else {
        return;
    };
    r.run(60);
    let y = r.particle().1.y;
    assert!(y < -2.0, "it falls away: {y}");
}

#[test]
fn gpu_leaving_a_two_sided_floor_still_meets_a_wall_in_the_same_step() {
    // Born on the floor, the wall's face at x = 0.02, within the first step.
    let e = traced(Vec3::new(1.0, 1.0, 0.0).normalize(), 0.0);
    let Some(mut r) = rig(e, Vec3::ZERO, Quat::IDENTITY) else {
        return;
    };
    block(
        &mut r.scene,
        Vec3::new(0.52, 1.0, 0.0),
        Vec3::new(1.0, 2.0, 4.0),
    );
    let mut r = two_sided(r);
    let mut far = f32::MIN;
    for _ in 0..20 {
        r.run(1);
        far = far.max(r.particle().1.x);
    }
    assert!(far < 0.02, "through the wall: {far}");
}

#[test]
fn gpu_a_piece_joining_a_world_of_static_particles_has_its_trees_warmed() {
    let e = traced(Vec3::NEG_Y, -9.8);
    let at = Vec3::new(0.0, 2.0, 0.0);
    let Some(mut r) = rig(e, at, Quat::IDENTITY).map(two_sided) else {
        return;
    };
    r.run(2);
    let ball = |s: &mut Scene| {
        let id = create_entity(s, "Ball", Some(Primitive::Sphere));
        s.world.set_static(id, true);
    };
    let mut alone = Scene::new();
    ball(&mut alone);
    let sparse = r#"{"entities": [], "next_entity_id": 1, "selected_entity_id": null}"#;
    let mut data = rusty_scene::parse_scene_text(sparse, "piece.scene").expect("a sparse scene");
    data.entities = alone.world.collect_entities();
    let mut warming = crate::warm::Warming::plan(&data);
    while r.r.warm_step(&data, &mut warming) {}
    ball(&mut r.scene);
    r.run(1);
    let c = &r.r.frame_counters;
    assert_eq!((c.ray_tree_rebuilds, c.ray_mesh_builds), (1, 0));
}
