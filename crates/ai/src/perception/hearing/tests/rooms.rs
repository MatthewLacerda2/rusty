use std::sync::Arc;

use glam::Vec3;
use rusty_acoustics::{Face, Gate, Opening, Point, SoundPaths, Zone};

/// Rooms of 10 m along x, 4 m high, a doorway in each wall between at `DOOR_Z`.
pub const DOOR_Z: f32 = 2.0;

pub fn rooms(n: usize) -> Arc<SoundPaths> {
    let mut paths = SoundPaths::default();
    for room in 0..n {
        let min = Vec3::new(room as f32 * 10.0, 0.0, 0.0);
        let amid = |z: f32| Point {
            at: min + Vec3::new(5.0, 1.5, z),
            gate: None,
        };
        paths.zones.push(Zone {
            min,
            max: min + Vec3::new(10.0, 4.0, 10.0),
            points: vec![amid(2.5), amid(7.5)],
            ..Zone::default()
        });
    }
    for wall in 1..n {
        let at = Vec3::new(wall as f32 * 10.0, 1.5, DOOR_Z);
        let opening = wall as u32 - 1;
        paths.openings.push(Opening {
            zones: [opening, opening + 1],
            width: 1.0,
            faces: vec![Face {
                min: at - Vec3::new(0.0, 1.5, 0.5),
                max: at + Vec3::new(0.0, 0.5, 0.5),
                way: Vec3::X,
            }],
            spots: vec![at],
        });
        let gate = Some(Gate { opening, spot: 0 });
        for zone in &mut paths.zones[wall - 1..=wall] {
            zone.points.push(Point { at, gate });
        }
    }
    for zone in &mut paths.zones {
        let n = zone.points.len() as u32;
        let pairs = (0..n).flat_map(|a| (a + 1..n).map(move |b| (a, b)));
        zone.links = pairs.filter_map(|(a, b)| zone.link(a, b)).collect();
    }
    Arc::new(paths)
}

/// A wall every 10 m along x but for its doorway, and a floor at y = 4.
pub fn is_walled(a: Vec3, b: Vec3) -> bool {
    let through_floor = (a.y - 4.0) * (b.y - 4.0) < 0.0;
    through_floor
        || (1..10).map(|k| k as f32 * 10.0).any(|x| {
            let part = (x - a.x) / (b.x - a.x);
            let z = a.z + (b.z - a.z) * part;
            part > 0.0 && part < 1.0 && (z - DOOR_Z).abs() >= 0.5
        })
}
