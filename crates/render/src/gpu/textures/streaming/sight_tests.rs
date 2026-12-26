use std::collections::BTreeMap;

use super::plan::plan;
use super::plan_tests::texture;
use super::sight::{Sights, HOLD};

fn frame(sights: &mut Sights, drawn: Option<f32>) {
    let drawn = drawn.map(|px| ("map".to_owned(), px));
    sights.note(drawn.into_iter().collect::<BTreeMap<_, _>>());
}

#[test]
fn a_texture_looked_away_from_keeps_its_size_for_the_hold_and_then_is_unseen() {
    let mut sights = Sights::default();
    frame(&mut sights, Some(300.0));
    assert_eq!(sights.of("map"), Some((300.0, true)));
    for _ in 1..HOLD {
        frame(&mut sights, None);
        assert_eq!(sights.of("map"), Some((300.0, false)));
    }
    frame(&mut sights, None);
    assert_eq!(sights.of("map"), None);
}

#[test]
fn a_texture_drawn_smaller_takes_the_smaller_size_after_the_hold() {
    let mut sights = Sights::default();
    frame(&mut sights, Some(300.0));
    for _ in 1..HOLD {
        frame(&mut sights, Some(40.0));
        assert_eq!(sights.of("map"), Some((300.0, true)));
    }
    frame(&mut sights, Some(40.0));
    assert_eq!(sights.of("map"), Some((40.0, true)));
    frame(&mut sights, Some(90.0));
    assert_eq!(sights.of("map"), Some((90.0, true)), "larger at once");
}

#[test]
fn a_size_repeated_just_below_the_largest_stands_once_the_largest_is_too_old() {
    let mut sights = Sights::default();
    let mut drawn = vec![400.0];
    drawn.extend((2..HOLD).map(|i| 385.0 + (i * 7 % 11) as f32));
    drawn.extend([40.0; HOLD as usize + 5]);
    for (at, &pixels) in drawn.iter().enumerate() {
        frame(&mut sights, Some(pixels));
        let window = &drawn[(at + 1).saturating_sub(HOLD as usize)..=at];
        let largest = window.iter().copied().fold(0.0, f32::max);
        assert_eq!(sights.of("map"), Some((largest, true)), "frame {at}");
    }
}

/// Map 0 is near one way and far the other; 1 is worn ahead, 2 and 3 behind.
#[test]
fn a_map_worn_near_one_way_and_far_the_other_is_not_read_at_each_turn() {
    const FRAMES: u32 = 6000;
    const TURN: u32 = 45;
    let mut sights = Sights::default();
    let mut maps = [0; 4].map(|_| texture(512, 9, None));
    let mut late = 0;
    for at in 0..FRAMES {
        let ahead = (at / TURN).is_multiple_of(2);
        let sizes = match ahead {
            true => [Some(400.0), Some(400.0), None, None],
            false => [Some(40.0), None, Some(400.0), Some(400.0)],
        };
        let varied =
            |i: u32, px: f32| px * (1.0 - 0.05 * ((at * 37 + i * 13) % 101) as f32 / 100.0);
        let drawn = (0..4).zip(sizes);
        sights.note(
            drawn
                .filter_map(|(i, px)| Some((i.to_string(), varied(i, px?))))
                .collect(),
        );
        for (i, map) in maps.iter_mut().enumerate() {
            let sight = sights.of(&i.to_string());
            map.pixels = sight.map(|(px, _)| px);
            map.grows = sight.is_some_and(|(_, drawn)| drawn);
        }
        let targets = plan(&maps, 0, 2_200_000).targets;
        for (map, target) in maps.iter_mut().zip(targets) {
            late += u32::from(target != map.dropped && at >= FRAMES / 10);
            map.dropped = target;
        }
    }
    assert_eq!(late, 0, "levels still moved after the first turns");
}

/// Runs of the same frame, longer and shorter than the hold, against each frame noted whole.
#[test]
fn a_repeated_frame_leaves_what_noting_it_again_would() {
    let (mut kept, mut whole) = (Sights::default(), Sights::default());
    let maps = ["a", "b", "c"];
    let mut quiet = 0;
    for run in 0..60u64 {
        let drawn: BTreeMap<String, f32> = (maps.iter().zip(1u64..))
            .filter(|(_, i)| (run * 5 + i * 3) % 4 != 0)
            .map(|(m, i)| (m.to_string(), ((run * 37 + i * 91) % 400) as f32))
            .collect();
        for at in 0..[1, 3, 50, HOLD + 7][run as usize % 4] {
            let before = maps.map(|m| kept.of(m));
            let moved = match at {
                0 => {
                    kept.note(drawn.clone());
                    true
                }
                _ => kept.repeat(),
            };
            whole.note(drawn.clone());
            let now = maps.map(|m| kept.of(m));
            assert_eq!(now, maps.map(|m| whole.of(m)), "run {run}, frame {at}");
            assert!(moved || now == before, "run {run}, frame {at}: unsaid");
            quiet += u32::from(!moved);
        }
    }
    assert!(quiet > 1000, "a repeat asks for no look: {quiet}");
}
