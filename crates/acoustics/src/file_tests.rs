use glam::Vec3;

use super::{decode, encode};
use crate::{BakedFrom, Echo, Face, Gate, Input, Opening, Point, Settings, SoundPaths, Zone};

fn zone(at: Vec3, by_hand: bool) -> Zone {
    let gate = Some(Gate {
        opening: 0,
        spot: 0,
    });
    let point = |at: Vec3, gate| Point { at, gate };
    let mut zone = Zone {
        min: at - 2.0,
        max: at + 2.0,
        volume: 64.0,
        open: !by_hand,
        by_hand,
        echo: Echo {
            length: 3.5,
            absorption: 0.25,
        },
        points: vec![
            point(Vec3::X, gate),
            point(at, None),
            point(at + Vec3::Z, None),
        ],
        links: Vec::new(),
    };
    zone.links = [(0, 1), (1, 2)]
        .iter()
        .filter_map(|&(a, b)| zone.link(a, b))
        .collect();
    zone
}

fn input(first: u32) -> Input {
    Input {
        shape: first,
        pose: first + 1,
        surface: first + 2,
    }
}

fn two_rooms() -> SoundPaths {
    SoundPaths {
        from: BakedFrom {
            settings: Settings::default(),
            cell: 0.25,
            floor: 7,
            colliders: vec![input(1), input(4)],
            hand_zones: vec![input(7)],
        },
        zones: vec![
            zone(Vec3::new(-3.0, 1.0, 0.0), false),
            zone(Vec3::new(4.0, 1.0, 0.0), true),
        ],
        openings: vec![Opening {
            zones: [0, 1],
            width: 1.5,
            faces: vec![Face {
                min: Vec3::new(1.0, 0.0, -0.75),
                max: Vec3::new(1.0, 2.0, 0.75),
                way: Vec3::X,
            }],
            spots: vec![Vec3::X],
        }],
    }
}

#[test]
fn what_is_written_reads_back_the_lengths_too() {
    let paths = two_rooms();
    let back = decode(&encode(&paths)).unwrap();
    assert_eq!(back, paths);
    assert_eq!(back.zones[0].links[1].length, 1.0);
    let empty = SoundPaths::default();
    assert_eq!(decode(&encode(&empty)), Ok(empty));
}

#[test]
fn a_file_cut_anywhere_or_with_more_after_it_is_refused() {
    let bytes = encode(&two_rooms());
    for len in 0..bytes.len() {
        assert!(decode(&bytes[..len]).is_err(), "cut at {len}");
    }
    let more = [&bytes[..], &[0]].concat();
    assert_eq!(decode(&more), Err("trailing bytes".into()));
}

#[test]
fn a_word_of_any_value_anywhere_is_refused_or_read_never_a_panic() {
    let bytes = encode(&two_rooms());
    for at in (0..bytes.len()).step_by(4) {
        for word in [u32::MAX, f32::NAN.to_bits(), f32::INFINITY.to_bits(), 9] {
            let mut bad = bytes.clone();
            bad[at..at + 4].copy_from_slice(&word.to_le_bytes());
            let Ok(paths) = decode(&bad) else { continue };
            for z in &paths.zones {
                let points = z.points.len() as u32;
                assert!(z.links.iter().all(|l| l.points[1] < points));
                assert!(z.points.iter().all(|p| p.at.is_finite()));
            }
            let zones = paths.zones.len() as u32;
            assert!(paths.openings.iter().all(|o| o.zones[1] < zones));
        }
    }
}

#[test]
fn an_index_past_its_list_is_refused() {
    let broken = |edit: fn(&mut SoundPaths)| {
        let mut paths = two_rooms();
        edit(&mut paths);
        decode(&encode(&paths)).unwrap_err()
    };
    assert!(broken(|p| p.zones[0].links[0].points = [1, 3]).contains("a link"));
    assert!(broken(|p| p.zones[0].links[0].points = [1, 1]).contains("a link"));
    assert!(broken(|p| p.openings[0].zones = [0, 2]).contains("an opening"));
    assert!(broken(|p| p.openings[0].zones = [1, 1]).contains("an opening"));
    assert!(broken(|p| p.openings[0].spots.clear()).contains("a point"));
    assert!(broken(|p| p.from.cell = f32::NAN).contains("out of range"));
    assert!(broken(|p| p.openings[0].faces.clear()).contains("no face"));
    assert!(broken(|p| p.openings[0].width = -1.0).contains("under zero"));
    assert!(broken(|p| p.openings[0].faces[0].min.x = 2.0).contains("inside out"));
    assert!(broken(|p| p.zones[1].echo.absorption = 1.5).contains("absorbs"));
    assert!(broken(|p| p.zones[1].echo.length = f32::INFINITY).contains("out of range"));
}
