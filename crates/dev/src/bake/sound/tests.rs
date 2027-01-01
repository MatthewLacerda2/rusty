use glam::{Mat4, Vec3};

use super::{Found, SoundInput};
use rusty_acoustics::{encode, Settings, SoundPaths};
use rusty_components::{SoundZoneComponent, TransformComponent};
use rusty_lighting::placement::test_level::block;
use rusty_navigation::NavigationGraph;
use rusty_scene::Scene;

mod corners;
mod echo;
mod edges;
mod levels;
mod zones;

type Box3 = ([f32; 3], [f32; 3]);

fn level(boxes: &[Box3]) -> Scene {
    let mut scene = Scene::new();
    for &(min, max) in boxes {
        block(&mut scene, Vec3::from(min), Vec3::from(max));
    }
    scene
}

/// A floor, a roof and four walls round the air from the origin to `size`.
fn shell([x, y, z]: [f32; 3]) -> Vec<Box3> {
    vec![
        ([-0.5, -0.5, -0.5], [x + 0.5, 0.0, z + 0.5]),
        ([-0.5, y, -0.5], [x + 0.5, y + 0.5, z + 0.5]),
        ([-0.5, 0.0, -0.5], [0.0, y, z + 0.5]),
        ([x, 0.0, -0.5], [x + 0.5, y, z + 0.5]),
        ([0.0, 0.0, -0.5], [x, y, 0.0]),
        ([0.0, 0.0, z], [x, y, z + 0.5]),
    ]
}

/// Two rooms 10 m a side with a wall between them, in pieces of `(low, high)` corners in y, z.
fn rooms(wall: &[([f32; 2], [f32; 2])]) -> Vec<Box3> {
    let mut all = shell([20.5, 4.0, 10.0]);
    let piece = |&([y0, z0], [y1, z1]): &([f32; 2], [f32; 2])| ([10.0, y0, z0], [10.5, y1, z1]);
    all.extend(wall.iter().map(piece));
    all
}

fn walk(scene: &Scene) -> NavigationGraph {
    let mut nav = NavigationGraph::from_scene(scene);
    nav.bake(scene);
    nav
}

fn bake(scene: &Scene) -> (SoundPaths, Found) {
    let nav = walk(scene);
    let input = SoundInput::gather(scene, Some(&nav), Settings::default());
    let baked = input.bake().expect("static colliders");
    check(&baked.0);
    baked
}

fn paths(boxes: &[Box3]) -> SoundPaths {
    bake(&level(boxes)).0
}

/// What holds for every bake: each opening's spots stand in both its zones, and in a zone every
/// point is reached from every other (a hand-placed box may hold two rooms).
fn check(paths: &SoundPaths) {
    for (o, opening) in paths.openings.iter().enumerate() {
        for zone in opening.zones {
            for (s, &at) in opening.spots.iter().enumerate() {
                let same = |p: &&rusty_acoustics::Point| {
                    p.at == at
                        && (p.gate).is_some_and(|g| (g.opening, g.spot) == (o as u32, s as u32))
                };
                let points = &paths.zones[zone as usize].points;
                assert_eq!(
                    points.iter().filter(same).count(),
                    1,
                    "opening {o} in {zone}"
                );
            }
        }
    }
    for (k, zone) in paths.zones.iter().enumerate().filter(|z| !z.1.by_hand) {
        let mut group: Vec<usize> = (0..zone.points.len()).collect();
        for _ in 0..zone.points.len() {
            for l in &zone.links {
                let [a, b] = l.points.map(|p| p as usize);
                let least = group[a].min(group[b]);
                (group[a], group[b]) = (least, least);
            }
        }
        assert!(
            group.iter().all(|&g| g == 0),
            "zone {k} in pieces: {group:?}"
        );
    }
}

/// How many zones have walls: the roof is walkable air too.
fn walled(paths: &SoundPaths) -> usize {
    paths.zones.iter().filter(|z| !z.open).count()
}

/// The zone of the point nearest a place.
fn zone_at(paths: &SoundPaths, at: Vec3) -> usize {
    let near = |z: &rusty_acoustics::Zone| {
        let far = z.points.iter().filter(|p| p.gate.is_none());
        far.map(|p| p.at.distance(at)).fold(f32::MAX, f32::min)
    };
    let zones = paths.zones.iter().enumerate();
    zones
        .min_by(|a, b| near(a.1).total_cmp(&near(b.1)))
        .expect("a zone")
        .0
}

fn by_hand(scene: &mut Scene, at: Vec3, size: Vec3) {
    let id = scene.add_entity("Zone".into());
    let place = TransformComponent {
        position: at,
        ..Default::default()
    };
    if let Some(mut t) = scene.world.transform_mut(id) {
        *t = place;
    }
    let zone = SoundZoneComponent {
        center: Vec3::ZERO,
        size,
        ..Default::default()
    };
    scene.world.set_sound_zone(id, Some(zone));
    assert_ne!(scene.world.local_to_world(id), Mat4::ZERO);
}

fn bytes(scene: &Scene) -> Vec<u8> {
    encode(&bake(scene).0)
}
