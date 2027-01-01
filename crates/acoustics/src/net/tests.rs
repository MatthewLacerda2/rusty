mod doors;
mod joins;
mod routes;
mod search;

use std::sync::Arc;

use glam::{Mat4, Vec3};

use super::{cut_end, cut_start, Net, Node, Route, Search};
use crate::{Face, Gate, Opening, Point, SoundPaths, Zone};

/// Rooms of 10 m along x from `x0`, 4 m high, a point amid each and one in each doorway: `doors`
/// gives the z of those in the wall after each room.
pub(super) fn rooms(x0: f32, doors: &[&[f32]]) -> Arc<SoundPaths> {
    let mut paths = SoundPaths::default();
    for room in 0..=doors.len() {
        let min = Vec3::new(x0 + room as f32 * 10.0, 0.0, 0.0);
        let middle = Point {
            at: min + Vec3::new(5.0, 1.0, 5.0),
            gate: None,
        };
        paths.zones.push(Zone {
            min,
            max: min + Vec3::new(10.0, 4.0, 10.0),
            points: vec![middle],
            ..Zone::default()
        });
    }
    for (wall, zs) in doors.iter().enumerate() {
        for &z in *zs {
            let at = Vec3::new(x0 + (wall as f32 + 1.0) * 10.0, 1.0, z);
            let opening = paths.openings.len() as u32;
            let gate = Some(Gate { opening, spot: 0 });
            let wall_x = x0 + (wall as f32 + 1.0) * 10.0;
            paths.openings.push(Opening {
                zones: [wall as u32, wall as u32 + 1],
                width: 1.0,
                // One flat face across the wall, as wide as the doorway.
                faces: vec![Face {
                    min: Vec3::new(wall_x, 0.0, z - 0.5),
                    max: Vec3::new(wall_x, 2.0, z + 0.5),
                    way: Vec3::new(10.0, 0.0, 0.0),
                }],
                spots: vec![at],
            });
            for zone in &mut paths.zones[wall..wall + 2] {
                zone.points.push(Point { at, gate });
            }
        }
    }
    for zone in &mut paths.zones {
        let n = zone.points.len() as u32;
        let pairs = (0..n).flat_map(|a| (a + 1..n).map(move |b| (a, b)));
        zone.links = pairs.filter_map(|(a, b)| zone.link(a, b)).collect();
    }
    Arc::new(paths)
}

pub(super) fn net(loaded: &[&Arc<SoundPaths>]) -> Net {
    let mut net = Net::default();
    net.follow(loaded);
    net
}

/// Walls every 10 m along x, a metre of doorway about each of `doors`.
pub(super) fn walled(doors: &'static [(f32, f32)]) -> impl Fn(Vec3, Vec3) -> bool {
    move |a, b| {
        (1..10).map(|k| k as f32 * 10.0).all(|x| {
            let part = (x - a.x) / (b.x - a.x);
            if !(part > 0.0 && part < 1.0) {
                return true;
            }
            let z = a.z + (b.z - a.z) * part;
            doors.iter().any(|d| d.0 == x && (d.1 - z).abs() < 0.5)
        })
    }
}

/// The shortest way between two places, by the points it turns at.
pub(super) fn way(
    net: &Net,
    from: Vec3,
    to: Vec3,
    clear: &dyn Fn(Vec3, Vec3) -> bool,
) -> Option<Route> {
    let sees = |place: Vec3, n: Node| {
        let at = net.at(n);
        at.is_some_and(|at| super::sees(at, place, clear) && !net.is_shut_between(at, place))
    };
    let seen = |place: Vec3, most| {
        let mut seen = net.seen_from(place, most, clear);
        seen.retain(|&n| sees(place, n));
        seen
    };
    let mut search = Search::default();
    search.begin(net, from, &seen(from, 8), 1000.0);
    assert!(search.go_on(net, usize::MAX));
    let ends = seen(to, 4).into_iter();
    let ways = ends.filter_map(|end| {
        let mut nodes = search.way_to(end)?;
        cut_start(&mut nodes, |n| sees(from, n));
        cut_end(&mut nodes, |n| sees(to, n));
        Route::new(net, nodes)
    });
    let length = |r: &Route| r.between(from, to).length;
    ways.min_by(|a, b| length(a).total_cmp(&length(b)))
}

pub(super) fn door(net: &mut Net, id: u32, open: bool, at: Vec3) {
    let size = Vec3::new(0.4, 2.0, 1.2);
    net.set_door(id, open, Vec3::ZERO, size, || Mat4::from_translation(at));
}
