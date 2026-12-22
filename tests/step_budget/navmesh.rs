//! A door in a level of tiles as busy as the full-size city's busiest (41 polygons), opened and
//! shut through the call Play's tick makes.

use std::time::Duration;

use glam::Vec3;
use rusty::navigation::test_support::{add_box, add_floor, add_obstacle};
use rusty::navigation::{NavBounds, NavPathStatus, NavigationGraph, Rebake, Rebuilt};
use rusty::scene::Scene;

use crate::yardstick::spent;

const TILE: f32 = 32.0;
const DOOR: Vec3 = Vec3::new(1.5 * TILE, 1.15, 1.5 * TILE);
/// Tiles a side: the door's and its neighbours.
const NEAR: i32 = 3;
/// Many more than the neighbours, so a first path that reads every tile shows.
const FAR: i32 = 8;

struct Level {
    scene: Scene,
    nav: NavigationGraph,
    door: u32,
    edge: f32,
}

impl Level {
    fn new(side: i32) -> Self {
        let mut scene = Scene::new();
        let edge = side as f32 * TILE;
        scene.nav_settings.bounds = Some(NavBounds::new(0.0, edge, 0.0, edge));
        add_floor(&mut scene, 0.0, edge, 0.0, edge);
        for z in 0..side {
            for x in 0..side {
                corner(&mut scene, Vec3::new(x as f32, 0.0, z as f32) * TILE);
            }
        }
        let door = add_obstacle(&mut scene, DOOR, Vec3::new(2.0, 2.0, 0.3), true);
        let nav = NavigationGraph::from_scene(&scene);
        let mut level = Self {
            scene,
            nav,
            door,
            edge,
        };
        level.nav.sync_changes(&mut level.scene);
        level.path();
        level
    }

    fn swing(&mut self) {
        let mut door = self.scene.world.nav_obstacle_mut(self.door).unwrap();
        door.carve = !door.carve;
    }

    fn sync(&mut self) {
        let rebake = self.nav.sync_changes(&mut self.scene);
        assert!(matches!(rebake, Rebake::Incremental(_)), "{rebake:?}");
    }

    fn path(&self) {
        let far = self.edge - 2.0;
        let (from, to) = (Vec3::new(2.0, 0.0, 2.0), Vec3::new(far, 0.0, far));
        let path = self.nav.calculate_path(from, to);
        assert_eq!(path.status, NavPathStatus::Complete);
    }
}

/// A street corner filling the tile at `at`: a kerb round four buildings, and poles along it.
fn corner(scene: &mut Scene, at: Vec3) {
    let mut block = |x: f32, z: f32, y: f32, (w, h, d): (f32, f32, f32)| {
        let min = at + Vec3::new(x, y, z);
        add_box(scene, min, min + Vec3::new(w, h, d));
    };
    block(6.0, 6.0, 0.0, (22.0, 0.15, 22.0));
    for (x, z) in [(9.0, 9.0), (19.0, 9.0), (9.0, 19.0), (19.0, 19.0)] {
        block(x, z, 0.15, (6.0, 9.0, 5.0));
    }
    for i in 0..4 {
        let along = 8.0 + 5.5 * i as f32;
        block(along, 6.6, 0.15, (0.2, 4.0, 0.2));
        block(6.6, along + 2.0, 0.15, (0.2, 4.0, 0.2));
    }
}

/// `nav_tile_rebuild_ms`: the door's tile rebuilt.
pub(super) fn tile_rebuild() -> Box<dyn FnMut() -> Duration> {
    let mut level = Level::new(NEAR);
    Box::new(move || {
        level.swing();
        spent(|| level.sync())
    })
}

/// `nav_first_path_ms`: corner to corner, the first path after the door's change.
pub(super) fn first_path() -> Box<dyn FnMut() -> Duration> {
    let mut level = Level::new(FAR);
    Box::new(move || {
        level.swing();
        level.sync();
        spent(|| level.path())
    })
}

#[test]
fn a_door_rebuilds_the_tile_it_touches_and_no_ring() {
    let mut level = Level::new(NEAR);
    let key = (DOOR.x as i32 / TILE as i32, DOOR.z as i32 / TILE as i32);
    let polygons = |l: &Level| l.nav.tile_polygons(key).expect("walkable").polys.len();
    let shut = polygons(&level);
    assert!(shut >= 41, "as busy as the city's busiest tile: {shut}");
    level.swing();
    level.sync();
    assert_ne!(polygons(&level), shut, "the door's tile was rebuilt");
    let one = Rebuilt {
        tiles: 1,
        cells_rasterised: (128 + 2 * 4) * (128 + 2 * 4), // and the 4 its erosion reads round it
    };
    assert_eq!(level.nav.last_rebuilt(), one);
}
