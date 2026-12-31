use std::time::{Duration, Instant};

use super::tests::{mb, wants};
use super::{Ask, AtlasFit, AtlasSize, Change, LampAtlas, Want};

const MB: u64 = 1 << 20;
const FRAME: Duration = Duration::from_millis(20);
const ROOM: u64 = 900 * MB;

/// A game drawn at 50 frames a second, its atlas at 32 MB.
struct Run {
    fit: AtlasFit,
    now: Instant,
    spare: u64,
    in_view: AtlasSize,
    changes: Vec<u64>,
}

impl Run {
    fn new() -> Self {
        let mut run = Self {
            fit: AtlasFit::default(),
            now: Instant::now(),
            spare: ROOM,
            in_view: AtlasSize::LEAST,
            changes: Vec::new(),
        };
        run.frame(wants(32));
        assert_eq!(mb(run.fit.size()), 32);
        run
    }

    fn frame(&mut self, want: Want) {
        let ask = Ask {
            wish: LampAtlas::Auto,
            want: Some(want),
            spare: Some(self.spare),
            unmade: false,
        };
        self.now += FRAME;
        if let Some(change) = self.fit.decide(self.now, &ask, self.in_view) {
            assert!(matches!(change, Change::Refit(_)), "{change:?}");
            self.changes.push(mb(self.fit.size()));
        }
    }

    fn millis(&mut self, millis: u128, want: u64) -> &[u64] {
        for _ in 0..millis / FRAME.as_millis() {
            self.frame(wants(want));
        }
        &self.changes
    }
}

#[test]
fn a_want_that_stands_grows_it_once_straight_to_the_size() {
    let mut run = Run::new();
    assert!(run.millis(480, 133).is_empty(), "not at once");
    assert!(run.fit.growing());
    assert_eq!(run.millis(60_000, 133), [256]);
    assert!(!run.fit.growing());
    let mut run = Run::new();
    assert_eq!(run.millis(60_000, 60), [64], "one step is enough");
}

#[test]
fn a_want_that_comes_and_goes_never_grows_it() {
    let mut run = Run::new();
    for _ in 0..200 {
        run.millis(400, 133);
        assert!(run.millis(400, 32).is_empty());
    }
}

#[test]
fn it_grows_to_what_stood_all_along_and_not_to_a_peak() {
    let mut run = Run::new();
    run.millis(400, 60);
    assert_eq!(run.millis(200, 500), [64]);
}

#[test]
fn a_smaller_want_shrinks_it_only_after_seconds_and_to_the_most_wanted_since() {
    let mut run = Run::new();
    run.millis(2000, 3);
    run.millis(100, 7);
    assert!(run.millis(2800, 3).is_empty());
    assert_eq!(run.millis(200, 3), [8]);
    let mut run = Run::new();
    assert!(run.millis(60_000, 17).is_empty(), "over half");
}

#[test]
fn what_dark_lamps_hold_is_not_taken_from_them() {
    let mut run = Run::new();
    let flicker = Want {
        now: 0,
        ..wants(32)
    };
    (0..1000).for_each(|_| run.frame(flicker));
    assert!(run.changes.is_empty());
}

#[test]
fn a_lamp_in_view_past_the_smaller_size_holds_it_back() {
    let mut run = Run::new();
    run.in_view = AtlasSize::within(32 * MB);
    assert!(run.millis(4900, 8).is_empty());
    assert_eq!(run.fit.held_back(), None, "nothing is due yet");
    assert!(run.millis(200, 8).is_empty());
    assert_eq!(run.fit.held_back().map(mb), Some(8));
    assert_eq!(run.fit.held_back(), None, "once a wait");
    run.in_view = AtlasSize::within(16 * MB);
    assert_eq!(run.millis(5100, 8), [16], "as far as it lets");
}

#[test]
fn a_card_that_runs_short_shrinks_it_that_frame_and_it_grows_back_after_seconds() {
    let mut run = Run::new();
    run.millis(1000, 133);
    run.in_view = AtlasSize::within(256 * MB);
    run.spare = 40 * MB;
    run.frame(wants(133));
    assert_eq!(run.changes, [256, 32], "whatever is in view");
    assert_eq!(run.millis(20_000, 133), [256, 32]);
    assert!(!run.fit.growing(), "drawing on brings nothing");
    run.spare = ROOM;
    assert_eq!(run.millis(4900, 133), [256, 32]);
    assert_eq!(run.millis(200, 133), [256, 32, 256]);
}

#[test]
fn growing_and_shrinking_in_turn_soon_stops() {
    let mut run = Run::new();
    // Ten minutes of a want that changes a little slower than the first shrinking waits.
    for _ in 0..50 {
        run.millis(6000, 60);
        run.millis(6000, 8);
    }
    assert!(run.changes.len() <= 4, "{:?}", run.changes);

    let mut run = Run::new();
    for _ in 0..50 {
        run.spare = 40 * MB;
        run.millis(6000, 60);
        run.spare = ROOM;
        run.millis(6000, 60);
    }
    assert!(run.changes.len() <= 4, "{:?}", run.changes);
}
