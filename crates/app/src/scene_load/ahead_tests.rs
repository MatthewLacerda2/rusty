use std::sync::Arc;

use glam::Vec3;

use super::fixture::world_at;
use super::GameWorld;
use rusty_components::NavMeshAgentComponent;
use rusty_core::paths;
use rusty_navigation::test_support::{add_box, add_floor};
use rusty_navigation::{NavigationGraph, Start};
use rusty_scene::create::defaults::{default_collider, default_rigidbody};
use rusty_scene::Scene;

const DT: f32 = 1.0 / 60.0;

/// A baked floor with a wall, crates falling onto each other and an agent that walks around.
fn scenes(tag: &str) -> (String, String) {
    let dir = rusty_test_support::temp::dir().join(format!("rusty_ahead_{tag}"));
    std::fs::create_dir_all(&dir).unwrap();
    let path = |name: &str| paths::to_slash(&dir.join(name));
    let mut start = Scene::new();
    add_floor(&mut start, 0.0, 4.0, 0.0, 4.0);
    rusty_edit::save_to_file(&start, &path("start.scene")).unwrap();
    let mut level = Scene::new();
    add_floor(&mut level, 0.0, 12.0, 0.0, 12.0);
    let wall = (Vec3::new(5.0, 0.0, 0.0), Vec3::new(6.0, 2.0, 9.0));
    add_box(&mut level, wall.0, wall.1);
    for n in 0..4 {
        let id = level.add_entity(format!("Crate_{n}"));
        let at = Vec3::new(9.0 + 0.3 * n as f32, 2.0 + 1.2 * n as f32, 6.0);
        level.world.transform_mut(id).unwrap().position = at;
        level.world.set_collider(id, Some(default_collider()));
        level.world.set_rigidbody(id, Some(default_rigidbody()));
    }
    let walker = level.add_entity("Walker".into());
    level.world.transform_mut(walker).unwrap().position = Vec3::new(2.0, 0.0, 2.0);
    let agent = NavMeshAgentComponent {
        active: true,
        radius: 0.3,
        speed: 5.0,
        acceleration: 50.0,
        target: Vec3::new(10.0, 0.0, 2.0),
        ..NavMeshAgentComponent::default()
    };
    level.world.set_nav_agent(walker, Some(agent));
    let bytes = NavigationGraph::baked_bytes(&level);
    level.put_baked_navmesh(Arc::from(bytes));
    rusty_edit::save_to_file(&level, &path("level.scene")).unwrap();
    (path("start.scene"), path("level.scene"))
}

/// Along X through the wall: what it hit, and how far.
const HIT: &str = "local hit, id, far = Physics.Raycast(4, 1, 3, 1, 0, 0) \
                   return tostring(hit) .. ' ' .. tostring(id) .. ' ' .. tostring(far)";

/// The level `load` brought in: a ray cast before its first step, then its poses 90 ticks on.
fn played(tag: &str, load: &str) -> (GameWorld, Vec<String>) {
    let (start, level) = scenes(tag);
    let (mut gw, _) = world_at(&start);
    gw.set_playing(true);
    gw.tick(DT);
    let ask = format!("Scene.{load}('{level}')");
    gw.script_manager().eval(&ask).unwrap();
    while gw.scene().borrow().find_entity_by_name("Walker").is_none() {
        gw.tick(DT);
    }
    let first = gw.script_manager().eval(HIT).unwrap();
    assert!(
        first.starts_with("true"),
        "a ray before the first step: {first}"
    );
    let tracked = gw.nav().borrow().tracks(&gw.scene().borrow());
    assert!(tracked, "the next tick only syncs the navmesh");
    (0..90).for_each(|_| _ = gw.tick(DT));
    let scene = gw.scene().borrow();
    let bits = |id: &u32| {
        let t = scene.world.transform(*id).unwrap();
        let (p, r) = (t.position.to_array(), t.rotation.to_array());
        format!("{id} {:?} {:?}", p.map(f32::to_bits), r.map(f32::to_bits))
    };
    let poses = scene.world.ids().iter().map(bits);
    let poses = std::iter::once(first).chain(poses).collect();
    drop(scene);
    (gw, poses)
}

#[test]
fn a_level_built_on_the_load_worker_plays_as_one_built_at_the_swap() {
    let (at_swap, want) = played("sync", "Load");
    let (ahead, got) = played("async", "LoadAsync");
    assert_eq!(got, want, "bit for bit");
    for gw in [&at_swap, &ahead] {
        let scene = gw.scene().borrow();
        let place = |name| {
            scene
                .world
                .world_position(scene.find_entity_by_name(name).unwrap())
        };
        assert!(place("Crate_0").y < 1.0, "the crates fell");
        assert!(place("Walker").x > 2.5, "the walker set off");
        let nav = gw.nav().borrow();
        assert_eq!(nav.last_start(), Some(Start::Restored));
    }
}

#[test]
fn an_edit_after_the_swap_reaches_what_was_built_ahead() {
    let (mut gw, _) = played("edited", "LoadAsync");
    let eval = |gw: &GameWorld, code: &str| gw.script_manager().eval(code).unwrap();
    assert!(eval(&gw, HIT).starts_with("true"), "the wall stands");
    let generation = gw.nav().borrow().bake_generation;
    let wall = gw.scene().borrow().world.ids()[1];
    eval(&gw, &format!("Scene.DestroyEntity({wall})"));
    (0..3).for_each(|_| _ = gw.tick(DT));
    assert!(eval(&gw, HIT).starts_with("false"), "its collider went too");
    let nav = gw.nav().borrow();
    assert_ne!(nav.bake_generation, generation, "its tiles rebaked");
}
