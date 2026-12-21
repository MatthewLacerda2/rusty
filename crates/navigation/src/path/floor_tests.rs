//! A shortcut on a level of two floors: the ground runs under a mezzanine the goal stands on.

use glam::Vec3;

use super::super::test_support::{add_box, add_floor, add_modifier};
use super::super::{NavArea, NavBounds, NavPathStatus, NavigationGraph};
use rusty_scene::Scene;

const MUD: u8 = 2;
const DECK: f32 = 3.0;

/// Mud at x 8..14, z 0..12; a block x 20..34, z 4..20 whose top, with a slab over the ground strip
/// z 0..4, is the mezzanine at y 3; stairs on z 8..12 climb from x 44 west onto it.
fn mezzanine() -> Scene {
    let mut scene = Scene::new();
    let s = &mut scene.nav_settings;
    s.bounds = Some(NavBounds::new(0.0, 48.0, 0.0, 20.0));
    (s.grid_spacing, s.agent_radius) = (0.25, 0.0);
    (s.max_step, s.max_slope, s.agent_height) = (0.5, 1.0, 2.0);
    s.areas.push(NavArea {
        name: "Mud".into(),
        cost: 4.0,
    });
    add_floor(&mut scene, -1.0, 49.0, -1.0, 21.0);
    add_modifier(
        &mut scene,
        Vec3::new(11.0, 0.0, 6.0),
        Vec3::new(6.0, 2.0, 12.0),
        MUD,
    );
    add_box(
        &mut scene,
        Vec3::new(20.0, 0.0, 4.0),
        Vec3::new(34.0, DECK, 20.0),
    );
    add_box(
        &mut scene,
        Vec3::new(20.0, 2.8, -1.0),
        Vec3::new(34.0, DECK, 4.0),
    );
    const STEPS: usize = 18;
    let (rise, tread) = (DECK / STEPS as f32, 10.0 / STEPS as f32);
    for i in 1..=STEPS {
        let east = 44.0 - (i - 1) as f32 * tread;
        let top = Vec3::new(east, i as f32 * rise, 12.0);
        add_box(&mut scene, Vec3::new(34.0, 0.0, 8.0), top);
    }
    scene
}

/// The straight walk from the start to the goal crosses the mud and ends on the ground right under
/// the goal, in a polygon the corridor passes on its way to the stairs: it is not the goal's floor.
#[test]
fn a_shortcut_never_ends_on_the_floor_under_its_corner() {
    let scene = mezzanine();
    let mut g = NavigationGraph::from_scene(&scene);
    g.bake(&scene);
    let (from, to) = (Vec3::new(2.0, 0.0, 3.0), Vec3::new(25.0, DECK, 3.0));
    let path = g.calculate_path(from, to);
    assert_eq!(path.status, NavPathStatus::Complete, "{:?}", path.corners);
    let last = path.corners.last().expect("a path");
    assert!((last.y - DECK).abs() < 0.3, "{:?}", path.corners);
    assert!(
        path.corners.iter().any(|c| c.z >= 12.0 && c.x < 20.0),
        "round the mud: {:?}",
        path.corners
    );
    assert!(
        path.corners.iter().any(|c| c.x > 34.0 && c.y < 0.3),
        "to the stairs' foot: {:?}",
        path.corners
    );
}
