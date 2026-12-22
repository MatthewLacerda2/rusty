use std::collections::BTreeMap;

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
