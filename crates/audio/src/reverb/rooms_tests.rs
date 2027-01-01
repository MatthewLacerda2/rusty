use std::cell::Cell;
use std::sync::Arc;

use glam::Vec3;

use super::super::{blend, ReverbState};
use crate::AudioMaestro;
use rusty_acoustics::{BakedFrom, Echo, Point, SoundPaths, Zone};
use rusty_components::{ReverbParams, ReverbPreset, ReverbZoneComponent};

/// One room 10 m a side about `x`, a point in its middle.
fn room(x: f32, length: f32) -> Arc<SoundPaths> {
    let at = Vec3::new(x, 1.5, 0.0);
    let zone = Zone {
        min: at - 5.0,
        max: at + 5.0,
        echo: Echo {
            length,
            absorption: 0.25,
        },
        points: vec![Point { at, gate: None }],
        ..Zone::default()
    };
    Arc::new(SoundPaths {
        from: BakedFrom {
            cell: 0.25,
            ..BakedFrom::default()
        },
        zones: vec![zone],
        openings: Vec::new(),
    })
}

fn placed(max: f32) -> ReverbZoneComponent {
    ReverbZoneComponent {
        min_distance: 4.0,
        max_distance: max,
        params: ReverbPreset::Tunnel.params().unwrap(),
        ..Default::default()
    }
}

#[test]
fn a_placed_zone_keeps_its_weight_and_the_room_fills_the_rest() {
    let hall = ReverbParams::of_room(10.0, 0.25);
    let tunnel = placed(8.0);
    let zones = [(Vec3::ZERO, &tunnel)];
    let at = |x: f32, room| blend(Vec3::X * x, &zones, room);
    // Inside it, and with no bake, nothing changes.
    for x in [0.0, 4.0, 6.0, 8.0, 20.0] {
        let today = at(x, None);
        assert_eq!(today.room, 0.0);
        if x <= 4.0 {
            assert_eq!(at(x, Some(hall)), today);
        }
    }
    let between = at(6.0, Some(hall));
    assert_eq!((between.weight, between.room, between.zones), (0.5, 0.5, 1));
    let mean = |a: f32, b: f32| (a + b) * 0.5;
    let p = between.params;
    assert!((p.wet - mean(tunnel.params.wet, hall.wet)).abs() < 1e-5);
    assert!((p.decay_time - mean(tunnel.params.decay_time, hall.decay_time)).abs() < 1e-5);
    let alone = at(20.0, Some(hall));
    assert_eq!((alone.params, alone.room, alone.zones), (hall, 1.0, 0));
}

#[test]
fn a_look_is_made_when_something_moved_and_once_more() {
    let mut m = AudioMaestro::default();
    let looks = Cell::new(0);
    let hear = |m: &mut AudioMaestro, x: f32, sets: &[&Arc<SoundPaths>]| {
        looks.set(0);
        m.hear_rooms(Vec3::new(x, 1.7, 0.0), sets, |_| {
            looks.set(looks.get() + 1);
            true
        });
        m.resolve_reverb(Vec3::ZERO, &[]);
        (looks.get(), m.reverb_state().params)
    };
    let (near, far) = (room(0.0, 4.0), room(20.0, 12.0));
    let ring = |length| ReverbParams::of_room(length, 0.25);
    assert_eq!(hear(&mut m, 1.0, &[&near]), (1, ring(4.0)));
    assert_eq!(hear(&mut m, 1.0, &[&near]).0, 1, "once more");
    assert_eq!(hear(&mut m, 1.0, &[&near]), (0, ring(4.0)), "still");
    assert_eq!(hear(&mut m, 2.0, &[&near]).0, 1, "moved");
    let (_, out) = hear(&mut m, 12.0, &[&near]);
    assert_eq!(out, ReverbParams::DRY, "outside every zone");
    assert_eq!(
        hear(&mut m, 12.0 + 4.0, &[&near, &far]).1,
        ring(12.0),
        "another scene's zone"
    );
    assert_eq!(hear(&mut m, 16.0, &[&near]).1, ReverbParams::DRY, "it left");
    hear(&mut m, 1.0, &[&near]);
    m.exit_play();
    assert_eq!(m.reverb_state(), ReverbState::DRY);
    assert_eq!(hear(&mut m, 1.0, &[&near]).0, 1, "Play looks anew");
}
