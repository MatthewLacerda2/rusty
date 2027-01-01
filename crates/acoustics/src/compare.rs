use std::cmp::Ordering;

/// What a bake read of one object: hashes, and no id, since a load renumbers entities.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Input {
    pub shape: u32,
    pub pose: u32,
    /// How it takes a sound, not where it stands.
    pub surface: u32,
}

/// The objects now that differ from the baked ones, by their place in the list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Difference {
    pub moved: Vec<usize>,
    /// Where they were, with another surface.
    pub resurfaced: Vec<usize>,
    pub added: Vec<usize>,
    pub removed: usize,
}

impl Difference {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// An object of a baked shape at a new pose has moved; one resized reads as removed and added.
pub fn compare(was: &[Input], now: &[Input]) -> Difference {
    let mut left = was.to_vec();
    left.sort_unstable();
    let mut fresh: Vec<usize> = (0..now.len()).collect();
    fresh.sort_by_key(|&k| now[k]);
    pair(&mut left, &mut fresh, |old, k| old.cmp(&now[k]));
    let place = |i: &Input| (i.shape, i.pose);
    let mut resurfaced = pair(&mut left, &mut fresh, |old, k| {
        place(old).cmp(&place(&now[k]))
    });
    let mut moved = pair(&mut left, &mut fresh, |old, k| old.shape.cmp(&now[k].shape));
    resurfaced.sort_unstable();
    moved.sort_unstable();
    fresh.sort_unstable();
    Difference {
        moved,
        resurfaced,
        added: fresh,
        removed: left.len(),
    }
}

/// Takes out of both the pairs `by` finds equal, one for one, and gives the second of each. Both
/// are in its order.
fn pair(
    left: &mut Vec<Input>,
    fresh: &mut Vec<usize>,
    by: impl Fn(&Input, usize) -> Ordering,
) -> Vec<usize> {
    let mut old = std::mem::take(left).into_iter().peekable();
    let mut met = Vec::new();
    fresh.retain(|&k| {
        while let Some(before) = old.next_if(|o| by(o, k) == Ordering::Less) {
            left.push(before);
        }
        let same = old.next_if(|o| by(o, k) == Ordering::Equal).is_some();
        if same {
            met.push(k);
        }
        !same
    });
    left.extend(old);
    met
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs(of: &[(u32, u32)]) -> Vec<Input> {
        let input = |&(shape, pose): &(u32, u32)| Input {
            shape,
            pose,
            surface: 0,
        };
        of.iter().map(input).collect()
    }

    #[test]
    fn a_move_an_addition_and_a_removal_are_told_apart() {
        let was = inputs(&[(1, 10), (1, 11), (2, 20), (3, 30), (3, 30)]);
        assert!(compare(
            &was,
            &inputs(&[(3, 30), (2, 20), (1, 11), (3, 30), (1, 10)])
        )
        .is_empty());
        let now = inputs(&[(4, 1), (3, 30), (1, 12), (1, 10), (2, 20)]);
        let expected = Difference {
            moved: vec![2],
            added: vec![0],
            removed: 1,
            ..Difference::default()
        };
        assert_eq!(compare(&was, &now), expected);
    }

    #[test]
    fn a_new_surface_is_told_from_a_move_of_the_same_shape() {
        let was = inputs(&[(1, 10), (1, 11), (1, 12)]);
        let mut now = inputs(&[(1, 12), (1, 9), (1, 11)]);
        now[0].surface = 5;
        let expected = Difference {
            moved: vec![1],
            resurfaced: vec![0],
            ..Difference::default()
        };
        assert_eq!(compare(&was, &now), expected);
    }

    #[test]
    fn everything_gone_or_everything_new_is_counted() {
        let some = inputs(&[(1, 1), (2, 2)]);
        assert_eq!(compare(&some, &[]).removed, 2);
        assert_eq!(compare(&[], &some).added, [0, 1]);
    }
}
