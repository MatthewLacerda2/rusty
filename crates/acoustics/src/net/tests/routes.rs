use std::f32::consts::FRAC_PI_2;

use super::*;

const DOORS: &[(f32, f32)] = &[(10.0, 2.0), (20.0, 8.0)];

#[test]
fn a_route_goes_through_the_doorways_and_turns_only_at_them() {
    let level = rooms(0.0, &[&[2.0], &[8.0]]);
    let net = net(&[&level]);
    let (from, to) = (Vec3::new(3.0, 1.0, 8.0), Vec3::new(26.0, 1.0, 1.0));
    let route = way(&net, from, to, &walled(DOORS)).unwrap();
    let doors = [Vec3::new(10.0, 1.0, 2.0), Vec3::new(20.0, 1.0, 8.0)];
    assert_eq!(route.points(), doors, "past the points amid the rooms");
    let travelled = route.between(from, to);
    let length = from.distance(doors[0]) + doors[0].distance(doors[1]) + doors[1].distance(to);
    assert!((travelled.length - length).abs() < 1e-3, "{travelled:?}");
    let angle = |a: Vec3, b: Vec3, c: Vec3| (b - a).angle_between(c - b);
    let turn = angle(from, doors[0], doors[1]) + angle(doors[0], doors[1], to);
    assert!((travelled.turn - turn).abs() < 1e-3, "{travelled:?}");
}

#[test]
fn a_bend_counts_by_its_angle_and_fades_where_a_stretch_is_short() {
    let level = rooms(0.0, &[&[5.0]]);
    let net = net(&[&level]);
    let clear = |_: Vec3, _: Vec3| true;
    let gate = net.seen_from(Vec3::new(10.0, 1.0, 5.0), 1, &clear);
    let route = Route::new(&net, gate).unwrap();
    let door = route.points()[0];
    let turn = |from: Vec3, to: Vec3| route.between(door + from, door + to).turn;
    assert!(turn(-Vec3::X * 4.0, Vec3::X * 4.0).abs() < 1e-3);
    assert!((turn(-Vec3::X * 4.0, Vec3::Z * 4.0) - FRAC_PI_2).abs() < 1e-3);
    assert!((turn(Vec3::X * 4.0, Vec3::X * 4.0) - 2.0 * FRAC_PI_2).abs() < 1e-3);
    let near = turn(-Vec3::X * 0.25, Vec3::Z * 4.0);
    assert!((near - FRAC_PI_2 / 2.0).abs() < 1e-3, "{near}");
    assert_eq!(turn(Vec3::ZERO, Vec3::Z * 4.0), 0.0);
}

#[test]
fn the_search_stops_at_its_reach_and_takes_the_same_of_two_equal_routes() {
    let level = rooms(0.0, &[&[2.0, 8.0], &[5.0]]);
    let net = net(&[&level]);
    let clear = walled(&[(10.0, 2.0), (10.0, 8.0), (20.0, 5.0)]);
    let from = Vec3::new(5.0, 1.0, 5.0);
    let seen = net.seen_from(from, 8, &clear);
    let last = net.seen_from(Vec3::new(25.0, 1.0, 5.0), 1, &clear)[0];
    let run = |reach: f32| {
        let mut search = Search::default();
        search.begin(&net, from, &seen, reach);
        search.go_on(&net, usize::MAX);
        search.way_to(last)
    };
    assert_eq!(run(10.0), None, "20 m off");
    let way = run(100.0).unwrap();
    assert_eq!(run(100.0).unwrap(), way);
    assert_eq!(net.at(*way.last().unwrap()), net.at(last));
}

#[test]
fn a_place_in_a_wall_or_outside_every_zone_sees_nothing() {
    let level = rooms(0.0, &[&[2.0]]);
    let net = net(&[&level]);
    let clear = |_: Vec3, _: Vec3| true;
    let inside = Vec3::new(5.0, 1.0, 5.0);
    assert!(!net.seen_from(inside, 8, &clear).is_empty());
    assert!(net.seen_from(inside + Vec3::Y * 30.0, 8, &clear).is_empty());
    assert!(net.seen_from(inside - Vec3::Z * 30.0, 8, &clear).is_empty());
    // A ray that starts in a solid looks past it, as the physics' does.
    let held = Vec3::new(3.0, 1.0, 3.0);
    let solid = |from: Vec3, to: Vec3| !(to == held && from != held);
    assert!(net.seen_from(held, 8, &solid).is_empty());
}

/// The search by the plain method, every link looked at.
fn plain(net: &Net, level: &SoundPaths, seen: &[Node], from: Vec3, to: Vec3) -> f32 {
    let mut best: Vec<(Vec3, f32)> = Vec::new();
    let starts = seen.iter().filter_map(|&n| net.at(n));
    best.extend(starts.map(|at| (at, at.distance(from))));
    for _ in 0..level.points() {
        for zone in &level.zones {
            for link in &zone.links {
                let [a, b] = link.points.map(|p| zone.points[p as usize].at);
                for (a, b) in [(a, b), (b, a)] {
                    let Some(&(_, length)) = best.iter().find(|p| p.0 == a) else {
                        continue;
                    };
                    let length = length + link.length;
                    match best.iter_mut().find(|p| p.0 == b) {
                        Some(p) => p.1 = p.1.min(length),
                        None => best.push((b, length)),
                    }
                }
            }
        }
    }
    best.iter()
        .find(|p| p.0 == to)
        .map_or(f32::INFINITY, |p| p.1)
}

#[test]
fn every_point_is_reached_by_as_short_a_way_as_the_plain_search_finds() {
    let mut level = (*rooms(0.0, &[&[1.0, 5.0, 9.0], &[3.0, 8.0], &[2.0, 6.0]])).clone();
    // Links left out at random, so most ways have corners.
    let mut k = 7_u32;
    for zone in &mut level.zones {
        zone.links.retain(|_| {
            k = k.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            k >> 16 & 3 != 0
        });
    }
    let level = Arc::new(level);
    let net = net(&[&level]);
    let from = Vec3::new(1.0, 1.0, 1.0);
    let seen = net.seen_from(from, 2, &walled(DOORS));
    let mut search = Search::default();
    search.begin(&net, from, &seen, 1000.0);
    // In parts, as a tick does it.
    let parts = (0..1000).position(|_| search.go_on(&net, 5));
    assert!(parts.unwrap() > 3, "{parts:?}");
    let mut reached = 0;
    let all = (0..net.pieces[0].at.len()).map(|at| Node {
        stamp: 1,
        at: at as u32,
    });
    for node in all {
        let to = net.at(node).unwrap();
        let found = search.way_to(node).and_then(|n| Route::new(&net, n));
        let length = found.map_or(f32::INFINITY, |r| r.between(from, to).length);
        let plain = plain(&net, &level, &seen, from, to);
        assert!(
            length == plain || (length - plain).abs() < 1e-3,
            "{to}: {length} {plain}"
        );
        reached += usize::from(length.is_finite());
    }
    assert!(reached > 6, "{reached}");
}
