use super::*;

const DOORS: &[(f32, f32)] = &[(10.0, 2.0), (20.0, 8.0)];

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

/// How many points were reached.
fn as_short(seed: u32) -> usize {
    let mut level = (*rooms(0.0, &[&[1.0, 5.0, 9.0], &[3.0, 8.0], &[2.0, 6.0]])).clone();
    // Links left out at random, so most ways have corners.
    let mut k = seed;
    for zone in &mut level.zones {
        zone.links.retain(|_| {
            k = k.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            k >> 16 & 1 == 0
        });
    }
    let level = Arc::new(level);
    let net = net(&[&level]);
    let from = Vec3::new(1.0, 1.0, 1.0);
    let seen = net.seen_from(from, 1, &walled(DOORS));
    let mut search = Search::default();
    search.begin(&net, from, &seen, 1000.0);
    // In parts, as a tick does it.
    while !search.go_on(&net, 1) {
        assert!(!search.holds(&net), "not done");
    }
    let nodes = (0..net.pieces[0].at.len()).map(|at| Node {
        stamp: 1,
        at: at as u32,
    });
    let reached = nodes.filter(|&node| {
        let to = net.at(node).unwrap();
        let found = search.way_to(node).and_then(|n| Route::new(&net, n));
        let length = found.map_or(f32::INFINITY, |r| r.between(from, to).length);
        let plain = plain(&net, &level, &seen, from, to);
        assert!(
            length == plain || (length - plain).abs() < 1e-3,
            "{seed}: {to}: {length} {plain}"
        );
        length.is_finite()
    });
    reached.count()
}

#[test]
fn every_point_is_reached_by_as_short_a_way_as_the_plain_search_finds() {
    let reached: usize = (1..40).map(as_short).sum();
    assert!(reached > 150, "{reached}");
}

#[test]
fn a_search_cut_short_by_a_scene_that_came_never_holds() {
    let (here, next) = (rooms(0.0, &[&[2.0], &[8.0]]), rooms(60.0, &[]));
    let mut net = net(&[&here]);
    let from = Vec3::new(1.0, 1.0, 1.0);
    let seen = net.seen_from(from, 1, &walled(DOORS));
    let mut search = Search::default();
    search.begin(&net, from, &seen, 1000.0);
    assert!(!search.go_on(&net, 1));
    net.follow(&[&here, &next]);
    assert!(search.is_cut(&net) && search.go_on(&net, 1));
    assert!(!search.holds(&net), "it never saw the far rooms");
    search.begin(&net, from, &seen, 1000.0);
    assert!(search.go_on(&net, usize::MAX) && search.holds(&net));
}
