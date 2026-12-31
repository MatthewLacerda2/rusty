use super::air::{Air, CELLS, OPEN, STEPS};
use super::{ratio, NARROWS};

/// Of a place's half width: from its mouth on, a street is its own place.
const MOUTH: f32 = 0.95;

/// Where a cell's clearance rises, as one of the 27 cells about it.
pub(super) const HERE: u8 = 13;
/// A clearance rising faster, in steps a cell, is not the middle of anything.
const RIDGE: f32 = 0.5 * STEPS;

/// Each cell's way to the neighbour whose clearance rises the most steeply. None from where no
/// much wider place is near: a room's middle, along a street, never a corner or a doorway.
pub(super) fn uphill(air: &Air, tall: f32) -> Vec<u8> {
    let mut out = vec![HERE; air.clear.len()];
    super::share(
        out.chunks_mut(CELLS).enumerate().collect(),
        |(block, to)| {
            for (k, to) in to.iter_mut().enumerate() {
                let cell = block * CELLS + k;
                let own = air.marks(cell);
                if own != 0 && own & OPEN == 0 {
                    let (rise, way) = steepest(air, cell);
                    if way != HERE && (rise > RIDGE || !climb(air, cell, tall)) {
                        *to = way;
                    }
                }
            }
        },
    );
    out
}

pub(super) fn toward(way: u8) -> [i32; 3] {
    let k = i32::from(way);
    [k % 3 - 1, k / 9 - 1, k / 3 % 3 - 1]
}

fn steepest(air: &Air, cell: usize) -> (f32, u8) {
    let own = air.clearance(cell);
    let inner = Air::inner(cell);
    let at = match inner {
        true => [0; 3],
        false => air.place(cell).map(|v| v as i32),
    };
    let mut best = (0.0, HERE);
    for k in (0..27).filter(|&k| k != HERE) {
        let by = toward(k);
        let n = match inner {
            true => Some(Air::within(cell, by)),
            false => air.cell([0, 1, 2].map(|a| at[a] + by[a])),
        };
        let Some(n) = n else { continue };
        if air.is_open(n) || air.clearance(n) <= own {
            continue;
        }
        let way = (by.iter().map(|b| b * b).sum::<i32>() as f32).sqrt();
        let rise = f32::from(air.clearance(n) - own) / way;
        if rise > best.0 {
            best = (rise, k);
        }
    }
    best
}

fn climb(air: &Air, cell: usize, tall: f32) -> bool {
    let own = air.clearance(cell);
    let reach = (f32::from(own) * MOUTH).max(2.0 * STEPS);
    let from = air.place(cell).map(|v| v as i32);
    let (mut here, mut at, mut gone) = (own, from, 0.0);
    loop {
        // Within the ball that is clear, so no wall is stepped through.
        let cells = f32::from(here) / STEPS;
        let hop = [8.0, 4.0, 2.0, 1.0].map(|part| (cells / part).max(1.0));
        let Some((there, to)) = (hop.into_iter()).find_map(|h| best(air, (here, at), h, tall))
        else {
            return at == from;
        };
        let before = (f32::from(here), gone);
        (here, at) = (there, to);
        gone = length([0, 1, 2].map(|a| at[a] - from[a]), tall) * STEPS;
        if ratio(own, here) {
            // Where on the way it grew so wide.
            let wide = f32::from(own) / NARROWS;
            let part = (wide - before.0) / (f32::from(here) - before.0);
            return before.1 + (gone - before.1) * part > reach;
        }
        if gone > reach {
            return true;
        }
    }
}

fn length([x, y, z]: [i32; 3], tall: f32) -> f32 {
    ((x * x + z * z) as f32 + (y as f32 * tall).powi(2)).sqrt()
}

fn best(air: &Air, (here, at): (u16, [i32; 3]), hop: f32, tall: f32) -> Option<(u16, [i32; 3])> {
    let (flat, up) = (hop as i32, (hop / tall).max(1.0) as i32);
    let (mut best, mut slope) = (None, 0.0);
    for k in (0..27).filter(|&k| k != HERE) {
        let [x, y, z] = toward(k);
        let by = [x * flat, y * up, z * flat];
        let to = [0, 1, 2].map(|a| at[a] + by[a]);
        let Some(next) = air.cell(to).filter(|&c| !air.is_open(c)) else {
            continue;
        };
        let there = air.clearance(next);
        if there <= here {
            continue;
        }
        let rise = f32::from(there - here) / length(by, tall);
        if rise > slope {
            (slope, best) = (rise, Some((there, to)));
        }
    }
    best
}
