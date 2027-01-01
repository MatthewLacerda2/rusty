use glam::{DVec3, Vec3};

use super::air::{Air, STEPS};
use super::cut::NONE;
use super::openings::joined;

/// Steps a turned wall's cells move a clearance by.
const SLACK: u16 = STEPS as u16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Space {
    /// The middle of its widest place.
    pub widest: Vec3,
    /// Metres across it there, level: between its walls, or to where it gives onto another space.
    pub width: f32,
    pub min: Vec3,
    pub max: Vec3,
    /// Cubic metres.
    pub volume: f32,
    /// Air near a surface with no walls around it: over a roof, a plain.
    pub open: bool,
    /// Its place in `Cut::by_hand`, when one marked it.
    pub by_hand: Option<usize>,
}

/// Numbers the spaces as they are met; `hand`: the first label of one marked by hand.
pub(super) fn describe(air: &Air, label: &mut [u32], hand: u32) -> Vec<Space> {
    let mut number = vec![NONE; label.len().min(1 + highest(label))];
    let (mut out, mut cells): (Vec<Space>, Vec<u64>) = (Vec::new(), Vec::new());
    let cell = air.columns.frame.cell;
    for (c, l) in label.iter_mut().enumerate().filter(|l| *l.1 != NONE) {
        let at = air.centre(c);
        let to = &mut number[*l as usize];
        if *to == NONE {
            *to = out.len() as u32;
            cells.push(0);
            out.push(Space {
                widest: at,
                width: 0.0,
                min: at,
                max: at,
                volume: 0.0,
                open: air.is_open(c),
                by_hand: l.checked_sub(hand).map(|k| k as usize),
            });
        }
        *l = *to;
        let space = &mut out[*to as usize];
        space.min = space.min.min(at - cell * 0.5);
        space.max = space.max.max(at + cell * 0.5);
        cells[*to as usize] += 1;
        space.open |= air.is_open(c);
    }
    for (space, cells) in out.iter_mut().zip(cells) {
        space.volume = cells as f32 * cell.powi(3);
    }
    out
}

/// Measures each space's widest place, of the clearances `clearance::across` left.
pub(super) fn widest(air: &Air, label: &[u32], spaces: &mut [Space]) {
    let mut most = vec![0; spaces.len()];
    let own = || (label.iter().enumerate()).filter(|l| *l.1 != NONE);
    for (c, &l) in own() {
        most[l as usize] = air.across(c).max(most[l as usize]);
    }
    let mut place = vec![Vec::new(); spaces.len()];
    for (c, &l) in own().filter(|&(c, &l)| air.across(c) + SLACK >= most[l as usize]) {
        place[l as usize].push(c);
    }
    for ((space, most), place) in spaces.iter_mut().zip(most).zip(place) {
        space.width = f32::from(most) / STEPS * 2.0 * air.columns.frame.cell;
        // Of two as wide, the larger, then the first.
        let places = joined(air, &place).into_iter().rev();
        if let Some(largest) = places.max_by_key(Vec::len) {
            space.widest = middle(air, &largest);
        }
    }
}

/// The cell nearest the middle of some.
pub(super) fn middle(air: &Air, cells: &[usize]) -> Vec3 {
    let at = |&c: &usize| air.centre(c).as_dvec3();
    let mean = cells.iter().map(at).sum::<DVec3>() / cells.len() as f64;
    let far = |c: &DVec3| c.distance_squared(mean);
    let near = (cells.iter().map(at)).min_by(|a, b| far(a).total_cmp(&far(b)));
    near.unwrap_or(mean).as_vec3()
}

fn highest(label: &[u32]) -> usize {
    let named = label.iter().filter(|&&l| l != NONE);
    named.max().map_or(0, |&l| l as usize)
}
