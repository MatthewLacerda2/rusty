/// What a bake read of one object: hashes, and no id, since a load renumbers entities.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Input {
    pub shape: u32,
    pub pose: u32,
}

/// The objects now that differ from the baked ones, by their place in the list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Difference {
    pub moved: Vec<usize>,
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
    let mut gone = was.to_vec();
    gone.sort_unstable();
    let mut order: Vec<usize> = (0..now.len()).collect();
    order.sort_by_key(|&k| now[k]);
    let mut fresh = Vec::new();
    let mut left = Vec::new();
    let mut held = gone.into_iter().peekable();
    for k in order {
        while let Some(old) = held.next_if(|old| *old < now[k]) {
            left.push(old);
        }
        if held.next_if_eq(&now[k]).is_none() {
            fresh.push(k);
        }
    }
    left.extend(held);
    let mut out = Difference::default();
    // Both are in shape order still.
    let mut left = left.into_iter().peekable();
    for k in fresh {
        while left.next_if(|old| old.shape < now[k].shape).is_some() {
            out.removed += 1;
        }
        match left.next_if(|old| old.shape == now[k].shape) {
            Some(_) => out.moved.push(k),
            None => out.added.push(k),
        }
    }
    out.removed += left.count();
    out.moved.sort_unstable();
    out.added.sort_unstable();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inputs(of: &[(u32, u32)]) -> Vec<Input> {
        let input = |&(shape, pose): &(u32, u32)| Input { shape, pose };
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
