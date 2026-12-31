use super::air::{Air, MOST, OPEN};
use super::flat::{toward, HERE};
use super::part::Part;
use super::{merge, ratio};

pub(super) const NONE: u32 = u32::MAX;
const DONE: u32 = 1 << 31;

pub(super) struct Basin {
    to: u32,
    pub widest: u16,
    pub open: bool,
    /// The space it cuts further.
    pub of: u32,
}

/// The widest cells first.
pub(super) fn order(air: &Air) -> Vec<u32> {
    let mut first = vec![0u32; usize::from(MOST) + 2];
    let cells = || {
        (0..air.clear.len())
            .map(|c| (c, air.clearance(c)))
            .filter(|c| c.1 > 0)
    };
    cells().for_each(|(_, d)| first[usize::from(MOST - d) + 1] += 1);
    for k in 1..first.len() {
        first[k] += first[k - 1];
    }
    let mut out = vec![0; first[first.len() - 1] as usize];
    for (cell, d) in cells() {
        let at = &mut first[usize::from(MOST - d)];
        out[*at as usize] = cell as u32;
        *at += 1;
    }
    out
}

/// Cuts each space of `label` further, and labels its cells by the parts.
pub(super) fn cut(air: &Air, uphill: &[u8], label: &mut [u32]) {
    let mut order = order(air);
    order.retain(|&cell| label[cell as usize] != NONE);
    let mut basins = Vec::new();
    for &cell in &order {
        let b = take(air, uphill, label, &mut basins, cell as usize);
        label[cell as usize] = b | DONE;
    }
    let mut number = vec![NONE; basins.len()];
    let mut parts = Vec::new();
    for l in label.iter_mut() {
        if *l == NONE || *l & DONE == 0 {
            *l = NONE;
            continue;
        }
        let b = root(&mut basins, *l & !DONE) as usize;
        if number[b] == NONE {
            number[b] = parts.len() as u32;
            parts.push(Part::of(&basins[b]));
        }
        *l = number[b];
    }
    merge::merge(air, label, parts);
}

fn take(air: &Air, uphill: &[u8], label: &[u32], basins: &mut Vec<Basin>, cell: usize) -> u32 {
    let (marks, of) = (air.marks(cell), label[cell]);
    let (own, open) = (marks & MOST, marks & OPEN != 0);
    let place = basins.len() as u32;
    let up = (uphill[cell] != HERE).then(|| {
        let by = toward(uphill[cell]);
        if Air::inner(cell) {
            return Some(Air::within(cell, by));
        }
        let at = air.place(cell);
        air.cell([0, 1, 2].map(|a| at[a] as i32 + by[a]))
    });
    let mut mine = (up.flatten())
        .filter(|&n| label[n] != NONE && label[n] & DONE != 0)
        .map(|n| root(basins, label[n] & !DONE))
        .filter(|&b| basins[b as usize].of == of)
        .unwrap_or(place);
    for n in air.beside(cell).into_iter().flatten() {
        // Only a cell with air is ever done.
        if label[n] == NONE || label[n] & DONE == 0 {
            continue;
        }
        let b = root(basins, label[n] & !DONE);
        let basin = &basins[b as usize];
        if basin.open != open || basin.of != of {
            continue;
        }
        if open || !ratio(own, basin.widest) {
            if mine == place {
                mine = b;
            } else if open || !ratio(own, basins[mine as usize].widest) {
                mine = join(basins, mine, b);
            }
        }
    }
    if mine == place {
        basins.push(Basin {
            to: place,
            widest: own,
            open,
            of,
        });
    }
    mine
}

fn root(basins: &mut [Basin], mut b: u32) -> u32 {
    while basins[b as usize].to != b {
        let up = basins[basins[b as usize].to as usize].to;
        basins[b as usize].to = up;
        b = up;
    }
    b
}

fn join(basins: &mut [Basin], a: u32, b: u32) -> u32 {
    let (a, b) = (a.min(b), a.max(b));
    if a != b {
        let widest = basins[b as usize].widest;
        basins[b as usize].to = a;
        basins[a as usize].widest = basins[a as usize].widest.max(widest);
    }
    a
}
