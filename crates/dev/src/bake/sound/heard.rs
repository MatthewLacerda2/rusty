//! Which spaces are zones: those a head can be in, and those that join two of them.

use glam::Vec3;

use super::gather::Floor;
use rusty_lighting::placement::spaces::Spaces;

pub(super) struct Heard {
    /// Per space.
    pub kept: Vec<bool>,
    /// Per space, the cells where a listener's head can be.
    pub cells: Vec<Vec<u32>>,
    /// Whether the navmesh reached any of it.
    pub reached: bool,
}

pub(super) fn heard(spaces: &Spaces, floor: Option<&Floor>, least: f32) -> Heard {
    let by_floor = floor.map(|f| within(spaces, f));
    let none = |c: &Vec<Vec<u32>>| c.iter().all(Vec::is_empty);
    let Some((mut cells, stood)) = by_floor.filter(|(cells, _)| !none(cells)) else {
        let mut cells = vec![Vec::new(); spaces.spaces.len()];
        for (c, s) in fits(spaces) {
            cells[s].push(c);
        }
        return Heard {
            kept: vec![true; cells.len()],
            cells,
            reached: false,
        };
    };
    let mut kept: Vec<bool> = (stood.iter().zip(&spaces.spaces))
        .map(|(&stood, s)| stood || s.by_hand.is_some())
        .collect();
    join(spaces, &mut kept, least);
    for (cells, _) in cells.iter_mut().zip(&kept).filter(|c| !c.1) {
        cells.clear();
    }
    Heard {
        kept,
        cells,
        reached: true,
    }
}

/// The cells a quarter of a metre clear on every side: a head is never in the others.
fn fits(spaces: &Spaces) -> impl Iterator<Item = (u32, usize)> + '_ {
    (0..spaces.cell_count()).filter_map(|c| {
        let space = spaces.space_of(c)?;
        (spaces.room(c) >= spaces.cell()).then_some((c as u32, space))
    })
}

fn within(spaces: &Spaces, floor: &Floor) -> (Vec<Vec<u32>>, Vec<bool>) {
    let mut stood = vec![false; spaces.spaces.len()];
    let near = Heights::of(spaces, &floor.columns, 0.0);
    // Unwidened: a floor's edge does not reach through a thin wall.
    let over = Heights::of(spaces, &floor.columns, floor.inset);
    let mut cells = vec![Vec::new(); spaces.spaces.len()];
    for (c, s) in fits(spaces) {
        let at = spaces.centre(c as usize);
        if near.hold(at) {
            cells[s].push(c);
            stood[s] = stood[s] || over.hold(at);
        }
    }
    (cells, stood)
}

/// Keeps the air that joins two openings of kept spaces, a shaft or the sky over a wall.
fn join(spaces: &Spaces, kept: &mut [bool], least: f32) {
    let ways: Vec<[usize; 2]> = (0..spaces.openings.len())
        .filter(|&o| super::mouths::is_wide(spaces, o, least))
        .map(|o| spaces.openings[o].spaces)
        .collect();
    let mut left = vec![true; kept.len()];
    loop {
        let mut count = vec![0; kept.len()];
        for &[a, b] in ways.iter().filter(|w| left[w[0]] && left[w[1]]) {
            count[a] += 1;
            count[b] += 1;
        }
        let ends: Vec<usize> = (0..kept.len())
            .filter(|&s| left[s] && !kept[s] && count[s] < 2)
            .collect();
        if ends.is_empty() {
            break;
        }
        ends.iter().for_each(|&s| left[s] = false);
    }
    // A ring of air that leads nowhere has no end to drop.
    loop {
        let grown: Vec<usize> = (ways.iter())
            .filter(|w| left[w[0]] && left[w[1]] && kept[w[0]] != kept[w[1]])
            .map(|w| if kept[w[0]] { w[1] } else { w[0] })
            .collect();
        if grown.is_empty() {
            return;
        }
        grown.iter().for_each(|&s| kept[s] = true);
    }
}

struct Heights {
    origin: Vec3,
    cell: f32,
    width: usize,
    of: Vec<Vec<(f32, f32)>>,
}

impl Heights {
    fn of(spaces: &Spaces, columns: &[(Vec3, Vec3)], less: f32) -> Self {
        let (origin, [width, _, depth]) = spaces.grid();
        let cell = spaces.cell();
        let mut of = vec![Vec::new(); width * depth];
        let range = |lo: f32, hi: f32, n: usize| {
            let first = ((lo + less) / cell - 0.5).ceil().max(0.0) as usize;
            let last = ((hi - less) / cell - 0.5).floor().max(-1.0) + 1.0;
            first..(last as usize).min(n)
        };
        for &(lo, hi) in columns {
            let (lo3, hi3) = (lo - origin, hi - origin);
            for z in range(lo3.z, hi3.z, depth) {
                for x in range(lo3.x, hi3.x, width) {
                    add(&mut of[z * width + x], (lo.y, hi.y));
                }
            }
        }
        Self {
            origin,
            cell,
            width,
            of,
        }
    }

    fn hold(&self, at: Vec3) -> bool {
        let at2 = ((at - self.origin) / self.cell).floor();
        let column = &self.of[at2.z as usize * self.width + at2.x as usize];
        column.iter().any(|&(lo, hi)| at.y >= lo && at.y <= hi)
    }
}

fn add(column: &mut Vec<(f32, f32)>, (lo, hi): (f32, f32)) {
    match column.iter_mut().find(|r| lo <= r.1 && hi >= r.0) {
        Some(r) => *r = (r.0.min(lo), r.1.max(hi)),
        None => column.push((lo, hi)),
    }
}
