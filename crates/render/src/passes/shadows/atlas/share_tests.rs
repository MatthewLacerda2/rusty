use super::super::plan::MIN_TILE;
use super::{share, Claim};

fn claim(importance: f32, faces: u32, settled: u32) -> Claim {
    Claim {
        importance,
        faces,
        settled,
        start: settled,
        holds_tiles: false,
    }
}

#[test]
fn sizes_come_down_least_important_first_and_room_goes_back_most_important_first() {
    let three = [claim(3.0, 6, 512), claim(2.0, 6, 512), claim(1.0, 6, 512)];
    assert_eq!(share(&three, 0), [Some(512), Some(512), Some(256)]);
    let spot = Claim {
        start: 128,
        ..claim(9.0, 1, 512)
    };
    let squeezed = [spot, three[0], three[1], three[2]];
    let got = share(&squeezed, 0);
    assert_eq!(got, [Some(512), Some(512), Some(512), Some(256)]);
    assert_eq!(share(&[spot], 254), [Some(128)], "idle tiles are not room");
    assert_eq!(share(&[claim(1.0, 6, 256)], 0), [Some(256)], "settled");
    assert!(share(&[], 0).is_empty());
}

#[test]
fn only_the_least_important_are_dropped_and_two_alike_never_take_turns() {
    let mut points: Vec<Claim> = (0..60).map(|i| claim(100.0 - i as f32, 6, 512)).collect();
    let got = share(&points, 0);
    assert!(got[..42].iter().all(|s| *s == Some(MIN_TILE)), "{got:?}");
    assert!(got[42..].iter().all(Option::is_none), "{got:?}");

    for i in (0..41).chain([42]) {
        points[i].holds_tiles = true;
    }
    let got = share(&points, 0);
    assert_eq!(
        (got[41], got[42]),
        (None, Some(MIN_TILE)),
        "holds its place"
    );
    points[41].importance = points[42].importance * 1.3;
    let got = share(&points, 0);
    assert_eq!((got[41], got[42]), (Some(MIN_TILE), None), "clearly more");
}
