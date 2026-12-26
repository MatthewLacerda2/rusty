use super::Arena;
use proptest::prelude::*;

#[test]
fn a_freed_range_is_taken_again_and_joins_its_neighbours() {
    let mut a = Arena::default();
    let [x, y, z, w] = [4, 2, 6, 3].map(|n| (a.take(n), n));
    assert_eq!([x.0, y.0, z.0, w.0], [0, 4, 6, 12]);
    a.give(x);
    a.give(z);
    assert_eq!((a.held(), a.end()), (5, 15));
    a.give(y);
    assert_eq!(a.take(12), 0, "the three are one hole");
    a.give((0, 12));
    a.give(w);
    assert_eq!(a, Arena::default(), "nothing held, nothing left");
    assert_eq!((a.take(0), a.end()), (0, 0));
}

proptest! {
    #[test]
    fn no_two_held_ranges_ever_overlap(ops in prop::collection::vec((0u32..9, any::<bool>()), 1..80)) {
        let mut a = Arena::default();
        let mut held: Vec<(u32, u32)> = Vec::new();
        for (n, gives) in ops {
            if gives && !held.is_empty() {
                a.give(held.swap_remove(n as usize % held.len()));
            } else if n > 0 {
                held.push((a.take(n), n));
            }
            let mut sorted = held.clone();
            sorted.sort_unstable();
            prop_assert!(sorted.windows(2).all(|w| w[0].0 + w[0].1 <= w[1].0), "{sorted:?}");
            prop_assert_eq!(a.held(), held.iter().map(|h| h.1).sum::<u32>());
            prop_assert_eq!(a.end(), sorted.last().map_or(0, |h| h.0 + h.1));
        }
    }
}
