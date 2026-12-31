use std::time::{Duration, Instant};

use super::{MemoryWatch, EVERY};

#[test]
fn the_card_is_read_again_a_second_later_and_not_before() {
    let start = Instant::now();
    let watch = |read_at| MemoryWatch {
        asked: false,
        read_at,
        card: None,
        reader: |_| None,
        fits: false,
        atlas: 0,
        structures: 0,
        table: None,
    };
    let read = watch(Some(start));
    assert!(!read.due(start), "the frame after the reading");
    assert!(!read.due(start + EVERY - Duration::from_millis(1)));
    assert!(read.due(start + EVERY));
    assert!(watch(None).due(start), "asked for just now");
}
