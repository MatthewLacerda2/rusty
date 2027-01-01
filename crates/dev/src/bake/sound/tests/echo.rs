use glam::Vec3;

use super::{bake, level, paths, shell, zone_at, Box3};
use rusty_acoustics::{SoundPaths, Zone};
use rusty_components::ReverbParams;

fn rings(zone: &Zone) -> ReverbParams {
    ReverbParams::of_room(zone.echo.length, zone.echo.absorption)
}

/// Every surface takes `absorption`.
fn of(boxes: &[Box3], absorption: f32) -> SoundPaths {
    let mut scene = level(boxes);
    for id in scene.world.ids_with_collider() {
        if let Some(mut c) = scene.world.collider_mut(id) {
            c.material.sound_absorption = absorption;
        }
    }
    bake(&scene).0
}

fn inside(paths: &SoundPaths) -> &Zone {
    paths.zones.iter().find(|z| !z.open).expect("a room")
}

#[test]
fn closed_boxes_ring_as_sabine_says() {
    for (size, absorption, decay) in [
        ([6.0, 3.0, 4.0], 0.25, 0.43),
        ([30.0, 10.0, 20.0], 0.25, 1.76),
        ([60.0, 3.0, 4.0], 0.05, 2.68),
    ] {
        let paths = of(&shell(size), absorption);
        let zone = inside(&paths);
        let got = rings(zone).decay_time;
        assert!((got / decay - 1.0).abs() < 0.15, "{size:?}: {got}");
        assert!((zone.echo.absorption - absorption).abs() < 1e-5);
        let [x, y, z] = size;
        let length = 2.0 * x * y * z / (x * y + y * z + z * x);
        let off = zone.echo.length / length - 1.0;
        assert!(off.abs() < 0.05, "{size:?}: {off}");
    }
}

#[test]
fn open_air_a_courtyard_and_a_room_of_one_floor_ring_in_that_order() {
    let room = shell([20.0, 6.0, 20.0]);
    let courtyard: Vec<Box3> = (room.iter().copied()).filter(|b| b.0[1] < 6.0).collect();
    let field = [room[0]];
    let at = Vec3::new(10.0, 1.7, 10.0);
    let ring = |boxes: &[Box3]| {
        let p = paths(boxes);
        rings(&p.zones[zone_at(&p, at)])
    };
    let [field, courtyard, room] = [ring(&field), ring(&courtyard), ring(&room)];
    assert!(field.decay_time * 1.5 < courtyard.decay_time);
    assert!(courtyard.decay_time * 1.5 < room.decay_time);
    assert!(field.wet * 1.2 < courtyard.wet && courtyard.wet * 1.2 < room.wet);
}

#[test]
fn a_zone_nothing_absorbs_in_and_one_nothing_comes_back_in_are_in_range() {
    let dead = rings(inside(&of(&shell([6.0, 3.0, 4.0]), 0.0)));
    assert_eq!((dead.decay_time, dead.wet), (20.0, 0.55));
    // The wall 60 m off is no wall of its own.
    let field = paths(&[
        ([0.0, -0.5, 0.0], [20.0, 0.0, 20.0]),
        ([80.0, -0.5, -40.0], [81.0, 40.0, 60.0]),
    ]);
    let field = field.zones[zone_at(&field, Vec3::new(10.0, 1.7, 10.0))].echo;
    assert_eq!(field.length, 0.0, "no ray hits twice");
    assert!(field.absorption > 0.5 && field.absorption < 1.0);
    let all = rings(inside(&of(&shell([6.0, 3.0, 4.0]), 1.0)));
    assert_eq!(all.wet, 0.0);
}

/// A street 30 m long, and across its middle a low tunnel with a walkway on top: the two zones.
fn tunnel_and_street(roof: bool) -> [Zone; 2] {
    let mut all = shell([30.0, 14.0, 6.0]);
    if !roof {
        all.remove(1);
    }
    all.push(([8.0, 0.0, 0.0], [22.0, 3.0, 1.5]));
    all.push(([8.0, 0.0, 4.5], [22.0, 3.0, 6.0]));
    all.push(([8.0, 3.0, 0.0], [22.0, 3.3, 6.0]));
    let p = paths(&all);
    let tunnel = |z: &&Zone| !z.open && z.max.y < 3.5;
    let street = |z: &&Zone| !z.open && z.max.y > 7.0 && z.max.x - z.min.x > 25.0;
    let zones = [p.zones.iter().find(tunnel), p.zones.iter().find(street)];
    zones.map(|z| z.expect("a zone").clone())
}

#[test]
fn a_tunnel_under_a_catwalk_has_its_own_reverb() {
    let [under, over] = tunnel_and_street(false);
    let [low, high] = [rings(&under), rings(&over)];
    assert!(low.wet > high.wet * 1.05, "{low:?} {high:?}");
    assert!(under.echo.length < over.echo.length);
}

#[test]
fn an_opening_takes_all_that_meets_it_in_either_zone() {
    // Two mouths of 9 square metres, of all the surface each zone has. The tunnel lies within
    // the street's box.
    let zones = tunnel_and_street(true);
    // Rays gone by a mouth meet none again: a little under, where the mouths are much of it.
    for (zone, (surface, off)) in zones.iter().zip([(186.0, 0.015), (1315.0, 0.004)]) {
        let want = 0.25 + 0.75 * 18.0 / surface;
        let got = zone.echo.absorption;
        assert!((got - want).abs() < off, "{got} for {want}");
    }
}

#[test]
fn an_openings_box_is_its_door_and_its_way_goes_to_the_second_zone() {
    let p = paths(&super::rooms(&[
        ([0.0, 0.0], [4.0, 4.0]),
        ([0.0, 6.0], [4.0, 10.0]),
    ]));
    let o = &p.openings[0];
    assert_eq!(o.faces.len(), 1, "{o:?}");
    let f = o.faces[0];
    let (lo, hi) = (Vec3::new(10.25, 0.0, 4.0), Vec3::new(10.25, 4.0, 6.0));
    assert!((f.min - lo).abs().max_element() < 0.4, "{o:?}");
    assert!((f.max - hi).abs().max_element() < 0.4, "{o:?}");
    assert!(f.max.x - f.min.x <= 0.25, "flat, to a cell: {o:?}");
    let middle = |z: u32| (p.zones[z as usize].min + p.zones[z as usize].max) * 0.5;
    assert!(f.way.dot(middle(o.zones[1]) - middle(o.zones[0])) > 1.0);
    assert!(f.way.normalize().x.abs() > 0.99, "{o:?}");
}
