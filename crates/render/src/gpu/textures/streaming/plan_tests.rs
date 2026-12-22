use super::plan::{plan, Candidate};

/// A square RGBA8 chain of `side` texels, drawn this frame when it has a size.
pub(super) fn texture(side: u32, dropped: u32, pixels: Option<f32>) -> Candidate {
    let full = 32 - side.leading_zeros();
    let levels = (0..full).map(|m| u64::from((side >> m).max(1)).pow(2) * 4);
    Candidate {
        side,
        dropped,
        coming: None,
        most: full - 1,
        pixels,
        grows: pixels.is_some(),
        levels: levels.collect(),
    }
}

/// Plans until nothing moves: the levels, and how many plans moved one.
fn settled(maps: &mut [Candidate], budget: u64) -> (Vec<u32>, usize) {
    for moves in 0..100 {
        let targets = plan(maps, 0, budget).targets;
        if maps.iter().zip(&targets).all(|(c, &t)| c.dropped == t) {
            return (targets, moves);
        }
        for (c, t) in maps.iter_mut().zip(targets) {
            c.dropped = t;
        }
    }
    panic!("the plan never settles");
}

#[test]
fn a_seen_texture_grows_to_what_its_screen_size_needs_and_one_level_more() {
    let near = texture(1024, 3, Some(1024.0));
    let far = texture(1024, 9, Some(16.0));
    let got = plan(&[near, far], 0, u64::MAX).targets;
    assert_eq!(got, [0, 5], "16 pixels need the 16² level, kept at 32²");
}

#[test]
fn with_room_in_the_budget_no_texture_loses_a_level() {
    let far = texture(1024, 0, Some(1.0));
    let unseen = texture(256, 1, None);
    let budget = far.bytes(0) + unseen.bytes(1);
    assert_eq!(plan(&[far, unseen], 0, budget).targets, [0, 1]);
}

#[test]
fn over_the_budget_the_unseen_then_the_farthest_lose_levels_first() {
    let near = texture(256, 0, Some(256.0));
    let far = texture(256, 0, Some(64.0));
    let unseen = texture(256, 0, None);
    let need: u64 = [&near, &far, &unseen].iter().map(|c| c.bytes(0)).sum();
    let got = plan(&[near, far, unseen], 0, need - 300_000);
    assert!(!got.over);
    assert_eq!(got.targets[0], 0, "the nearest keeps its top level");
    assert_eq!(got.targets[1], 0, "the unseen one alone frees enough");
    assert!(got.targets[2] >= 1, "{:?}", got.targets);
    let maps = [
        texture(256, 0, Some(256.0)),
        texture(256, 0, Some(64.0)),
        texture(256, 8, None),
    ];
    let got = plan(&maps, 0, need - 400_000).targets;
    assert_eq!(got, [0, 1, 8], "nothing unseen left to give: the far one");
}

#[test]
fn unseen_textures_give_levels_evenly() {
    let maps = [0; 4].map(|_| texture(512, 0, None));
    let one_each: u64 = maps.iter().map(|c| c.bytes(1)).sum();
    assert_eq!(plan(&maps, 0, one_each).targets, [1; 4]);
    assert_eq!(plan(&maps, 0, one_each - 1).targets, [2, 1, 1, 1]);
}

#[test]
fn the_budget_holds_the_total_and_says_when_it_cannot() {
    let maps: Vec<_> = (0..4).map(|_| texture(512, 0, Some(512.0))).collect();
    let budget = 1 << 20;
    let got = plan(&maps, 0, budget);
    let held = maps.iter().zip(&got.targets).map(|(c, &t)| c.bytes(t));
    let total: u64 = held.sum();
    assert!(total <= budget && !got.over, "{total} over {budget}");
    let crowded = plan(&maps, 2 << 20, budget);
    assert!(crowded.over, "what does not stream already passes it");
    assert!(crowded.targets.iter().zip(&maps).all(|(&t, c)| t == c.most));
    let none = plan(&[], 0, 0);
    assert!(!none.over && none.targets.is_empty(), "{none:?}");
}

#[test]
fn an_eye_inside_the_bounds_needs_every_level_and_a_nan_size_keeps_its_own() {
    let inside = texture(512, 4, Some(f32::INFINITY));
    let nan = texture(512, 4, Some(f32::NAN));
    assert_eq!(plan(&[inside, nan], 0, u64::MAX).targets, [0, 4]);
}

#[test]
fn a_level_moves_only_from_a_texture_two_levels_better_off_and_not_back() {
    let budget = texture(512, 0, None).bytes(0) + texture(512, 1, None).bytes(1);
    let pair = |a: f32, b: f32| [texture(512, 0, Some(a)), texture(512, 1, Some(b))];
    let (kept, moves) = settled(&mut pair(400.0, 512.0), budget);
    assert_eq!((kept, moves), (vec![0, 1], 0), "a little nearer moves none");
    let mut maps = pair(100.0, 512.0);
    let (given, _) = settled(&mut maps, budget);
    assert_eq!(
        given,
        [1, 0],
        "the far one's top level went to the near one"
    );
    maps[0].pixels = Some(400.0);
    let (after, moves) = settled(&mut maps, budget);
    assert_eq!((after, moves), (vec![1, 0], 0), "and does not come back");
}

#[test]
fn needs_past_the_budget_settle_and_share_the_lack() {
    let mut maps: Vec<_> = (0..9u32)
        .map(|i| texture(256 << (i % 3), i % 5, Some(100.0 + 90.0 * i as f32)))
        .collect();
    let (levels, moves) = settled(&mut maps, 1 << 20);
    assert!(moves <= 3, "{moves} plans to settle at {levels:?}");
    assert!(!plan(&maps, 0, 1 << 20).over);
}

#[test]
fn a_texture_that_cannot_be_read_takes_no_room_from_another() {
    let mut stuck = texture(512, 3, Some(512.0));
    stuck.grows = false;
    let unseen = texture(512, 0, None);
    let budget = stuck.bytes(3) + unseen.bytes(0);
    assert_eq!(plan(&[stuck, unseen], 0, budget).targets, [3, 0]);
}

#[test]
fn a_read_in_flight_holds_its_room() {
    let mut reading = texture(512, 3, None);
    reading.coming = Some(0);
    let budget = reading.bytes(0);
    let asks = texture(512, 9, Some(1.0));
    let got = plan(&[reading, asks], 0, budget).targets;
    assert_eq!(got[0], 1, "over with it: {got:?}");
}
