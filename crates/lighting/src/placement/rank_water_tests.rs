use glam::Vec3;

use super::super::spaces::Spaces;
use super::super::test_level::{block, boxes};
use super::super::{survey, triangles};
use super::*;
use crate::lightmap::Rays;
use rusty_components::{MaterialAsset, MaterialComponent, RenderMode};
use rusty_scene::create::{create_entity, Primitive};
use rusty_scene::lighting::floor::FloorGrid;
use rusty_scene::Scene;

/// Two sealed 8 m rooms: water `depth` deep over the first's floor, the second dry.
fn flooded(depth: f32) -> Scene {
    let mut scene = Scene::new();
    let s = &mut scene;
    let add = |s: &mut Scene, lo: [f32; 3], hi: [f32; 3]| block(s, Vec3::from(lo), Vec3::from(hi));
    for x in [0.0, 10.0] {
        add(s, [x - 0.3, -0.3, -0.3], [x + 8.3, 0.0, 8.3]);
        add(s, [x - 0.3, 4.0, -0.3], [x + 8.3, 4.3, 8.3]);
        for side in [x - 0.3, x + 8.0] {
            add(s, [side, 0.0, 0.0], [side + 0.3, 4.0, 8.0]);
        }
        for z in [-0.3, 8.0] {
            add(s, [x - 0.3, 0.0, z], [x + 8.3, 4.0, z + 0.3]);
        }
    }
    let water = create_entity(s, "Water", Some(Primitive::Plane));
    s.world.set_static(water, true);
    s.world.set_collider(water, None);
    if let Some(mut t) = s.world.transform_mut(water) {
        t.position = Vec3::new(4.0, depth, 4.0);
        t.scale = Vec3::new(8.0 / 15.0, 1.0, 8.0 / 15.0);
    }
    let look = MaterialAsset {
        render_mode: RenderMode::Transparent,
        ..MaterialAsset::default()
    };
    s.materials.insert("water".into(), look);
    s.world
        .set_material(water, Some(MaterialComponent::new("water")));
    scene
}

#[test]
fn a_waded_room_is_reached_though_none_of_its_floor_is_stood_on() {
    let scene = flooded(0.5);
    let solids = boxes(&scene);
    let spaces = Spaces::find(&solids, 0.5).expect("a room");
    let rays = Rays::build(triangles(&solids));
    let navmesh = FloorGrid::from_static(&scene, 0.5).expect("a floor");
    let floors = survey(&scene, Some(navmesh), 0.5).expect("a floor");
    let wet = |(at, ..): (Vec2, f32, f32)| at.cmpgt(Vec2::ZERO).all() && at.max_element() < 8.0;
    let stood = |f: (Vec2, f32, f32)| f.1 < 1.0 && wet(f);
    assert!(
        !super::floors(&floors.grid).any(stood),
        "no capture lands in the water"
    );
    let room = spaces.at(Vec3::new(4.0, 1.5, 4.0)).expect("a room");
    let ranks = of(&spaces, &rays, Some(&floors));
    assert_eq!(ranks[room], Rank::Reached);
}
