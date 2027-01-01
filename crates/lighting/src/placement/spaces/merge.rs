use std::collections::BTreeSet;
use std::sync::Mutex;

use super::air::{Air, CELLS};
use super::cut::NONE;
use super::part::{Part, Share, FACE};
use rusty_core::collections::Map;

/// Cells: the grid cannot measure a narrower space.
const LEAST: f32 = 2.0;

/// Gives a part that is no space of its own to a neighbour at least as wide.
pub(super) fn merge(air: &Air, label: &mut [u32], parts: Vec<Part>) {
    give(air, label, parts, super::part::home);
}

/// Gives each walled space of fewer cells to the neighbour it opens to most.
pub(super) fn small(air: &Air, label: &mut [u32], cells: u64) {
    let mut parts: Vec<Part> = Vec::new();
    for (c, &l) in label.iter().enumerate().filter(|l| *l.1 != NONE) {
        if parts.len() <= l as usize {
            parts.resize_with(l as usize + 1, Part::default);
        }
        parts[l as usize].holds(air.clearance(c), air.is_open(c));
    }
    give(air, label, parts, |parts, k| {
        let own = &parts[k as usize];
        let little = !own.open && own.cells < cells;
        let most = (own.shares.iter()).max_by_key(|(&n, s)| (s.area, std::cmp::Reverse(n)));
        most.filter(|_| little).map(|(&n, _)| n)
    });
}

/// Joins each part to the one `home` names, the shallowest first.
fn give(
    air: &Air,
    label: &mut [u32],
    mut parts: Vec<Part>,
    home: impl Fn(&[Part], u32) -> Option<u32>,
) {
    measure(air, label, &mut parts);
    let mut to: Vec<u32> = (0..parts.len() as u32).collect();
    let key = |parts: &[Part], k: u32| (parts[k as usize].depth().to_bits(), k);
    let all = 0..parts.len() as u32;
    let mut left: BTreeSet<(u32, u32)> = (all.filter(|&k| parts[k as usize].area > 0))
        .map(|k| key(&parts, k))
        .collect();
    while let Some((_, k)) = left.pop_first() {
        let Some(into) = home(&parts, k) else {
            continue;
        };
        to[k as usize] = into;
        left.remove(&key(&parts, into));
        let gone = std::mem::take(&mut parts[k as usize]);
        for (&n, &share) in gone.shares.iter().filter(|n| *n.0 != into) {
            left.remove(&key(&parts, n));
            parts[n as usize].shut(k);
            parts[n as usize].opens(into, share);
            parts[into as usize].opens(n, share);
            left.insert(key(&parts, n));
        }
        parts[into as usize].shut(k);
        parts[into as usize].cells += gone.cells;
        if parts[into as usize].area > 0 {
            left.insert(key(&parts, into));
        }
    }
    for l in label.iter_mut().filter(|l| **l != NONE) {
        while to[*l as usize] != *l {
            *l = to[*l as usize];
        }
        let part = &parts[*l as usize];
        if !part.open && part.across() < LEAST {
            *l = NONE;
        }
    }
}

fn measure(air: &Air, label: &[u32], parts: &mut [Part]) {
    let sums = Mutex::new((vec![0u64; parts.len()], Map::<(u32, u32), Share>::default()));
    let (open, blocks): (Vec<bool>, Vec<usize>) = (
        parts.iter().map(|p| p.open).collect(),
        (0..air.blocks.len()).collect(),
    );
    super::share(blocks.chunks(1024).collect(), |some: &[usize]| {
        let (mut cells, mut shares) = (Map::<u32, u64>::default(), Map::default());
        for cell in some.iter().flat_map(|b| b * CELLS..(b + 1) * CELLS) {
            let own = label[cell];
            if own == NONE {
                continue;
            }
            *cells.entry(own).or_default() += 1;
            met(air, label, &open, cell, &mut shares);
        }
        let mut sums = sums.lock().unwrap_or_else(|e| e.into_inner());
        for (part, n) in cells {
            sums.0[part as usize] += n;
        }
        for (pair, share) in shares {
            sums.1.entry(pair).or_default().add(share);
        }
    });
    let (cells, shares) = sums.into_inner().unwrap_or_else(|e| e.into_inner());
    for (part, cells) in parts.iter_mut().zip(cells) {
        part.cells = cells;
    }
    for ((a, b), share) in shares {
        parts[a as usize].opens(b, share);
        parts[b as usize].opens(a, share);
    }
}

/// Adds what a cell shares with the parts beside it, each pair once.
fn met(air: &Air, label: &[u32], open: &[bool], cell: usize, shares: &mut Map<(u32, u32), Share>) {
    let own = label[cell];
    let mut met = [(NONE, 0u8, 0u16); 6];
    for (side, n) in air.beside(cell).into_iter().enumerate() {
        let Some(n) = n.filter(|&n| label[n] != NONE && label[n] > own) else {
            continue;
        };
        // Up to the sky is no way out.
        if open[own as usize] != open[label[n] as usize] && side >= 4 {
            continue;
        }
        if let Some(m) = met.iter_mut().find(|m| m.0 == label[n] || m.0 == NONE) {
            *m = (label[n], m.1 + 1, m.2.max(air.clearance(n)));
        }
    }
    for (other, faces, clear) in met.into_iter().filter(|m| m.0 != NONE) {
        // A slope is not as large as its steps.
        let share = Share {
            area: (f32::from(faces).sqrt() * FACE) as u64,
            widest: clear.min(air.clearance(cell)),
        };
        shares.entry((own, other)).or_default().add(share);
    }
}
