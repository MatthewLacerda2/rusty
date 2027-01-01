//! What the sound paths hear of the World: the scenes loaded, the doors, the static walls.

use std::cell::RefCell;
use std::rc::Rc;

use crate::resources::Resources;
use crate::world::World;
use rusty_audio::occlusion::routes::Walls;
use rusty_audio::Propagation;
use rusty_physics::PhysicsWorld;
use rusty_scene::sound_paths::blocks_routes;
use rusty_scene::{game_camera_from_scene, Scene};

pub(crate) fn walls(
    scene: Rc<RefCell<Scene>>,
    physics: Rc<RefCell<Option<PhysicsWorld>>>,
) -> Walls {
    Box::new(move |from, to, ignore| {
        let (Ok(scene), Ok(physics)) = (scene.try_borrow(), physics.try_borrow()) else {
            return false;
        };
        let skip = super::own(&scene, ignore);
        let blocks = |id| !skip.contains(&id) && blocks_routes(&scene, id);
        let hit = |p: &PhysicsWorld| p.segment_hit(from, to, blocks);
        physics.as_ref().and_then(hit).is_some()
    })
}

/// A scene's first voices start before its first tick.
pub(super) fn before_start(world: &World, res: &Resources) {
    follow(world, res);
    let scene = world.scene.borrow();
    let listener = game_camera_from_scene(&res.camera.borrow(), &scene).position;
    res.audio.borrow_mut().listen_from(listener);
}

pub(super) fn follow(world: &World, res: &Resources) {
    let scene = world.scene.borrow();
    let sets = scene.sound_paths_sets();
    let mut loaded: Vec<_> = (sets.iter())
        .filter_map(|(handle, paths)| Some((*handle, paths.as_ref()?)))
        .collect();
    let mut audio = res.audio.borrow_mut();
    audio.set_level_propagation(scene.sound_propagation);
    if scene.is_playing() && audio.tell_unbaked(!loaded.is_empty()) {
        log::warn!(
            "[Audio] sound is set to travel by Paths and this level has none baked: it plays \
             Simple. Run Audio.BakePaths()."
        );
    }
    let paths = audio.propagation() == Propagation::Paths;
    let routes = audio.routes_mut();
    routes.set_offset(scene.loaded.origin.offset_f32());
    // The tick lets go of the net and the search.
    if !paths {
        return;
    }
    let net = routes.net_mut();
    // A ray would go through the walls of a scene physics has not taken in yet.
    let behind = (res.physics.borrow().as_ref()).is_some_and(PhysicsWorld::casts_miss_joined);
    loaded.retain(|l| !behind || net.has(l.1));
    net.follow(&loaded.iter().map(|l| l.1).collect::<Vec<_>>());
    let world = &scene.world;
    let mut doors = world.ids_with_audio_portal();
    doors.sort_unstable();
    net.keep_doors(|id| doors.binary_search(&id).is_ok());
    for &id in &doors {
        if let Some(door) = world.audio_portal(id) {
            let placed = || scene.authored_placement(id);
            // An inactive one shuts nothing, and keeps the place it was first taken at.
            let open = door.open || !world.is_active_in_hierarchy(id);
            net.set_door(id, open, door.center, door.size, placed);
        }
    }
    if behind {
        return;
    }
    for id in net.idle_doors() {
        if loaded.iter().any(|l| scene.member_of_handle(id, l.0)) {
            let name = world.name(id).map(|n| n.clone()).unwrap_or_default();
            log::warn!(
                "[Audio] the AudioPortal on '{name}' is over no opening of the sound paths: \
                 shutting it changes nothing. Move its box onto the doorway, or bake again if \
                 the doorway is newer than the paths."
            );
        }
    }
}
