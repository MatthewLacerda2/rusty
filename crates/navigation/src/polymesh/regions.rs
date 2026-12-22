//! Recast's monotone partition (`rcBuildRegionsMonotone`), chosen over the watershed: one sweep
//! per row, no distance field, and every region is a single run on each row it covers, so no
//! region holds a hole and contours need no hole merging. Its polygons run longer and thinner than
//! the watershed's; stage 2's funnel walks them as well. A region has one area.

use super::compact::{Compact, Con};

const NULL_NEI: u32 = u32::MAX;

#[derive(Clone, Copy, Default)]
struct Sweep {
    /// The region below every span of the sweep reaches, `0` none, [`NULL_NEI`] several.
    nei: u32,
    /// How many of the sweep's spans reach `nei`.
    ns: u32,
    id: u32,
}

/// Each span's region, `1..count`; `0` for none. Returns `(regions, count)`.
pub(super) fn monotone(c: &Compact) -> (Vec<u32>, u32) {
    let mut reg = vec![0u32; c.spans.len()];
    let mut next = 1u32;
    let mut below = Vec::new();
    let same = |i: usize, con: Con| match con {
        Con::Inner(a) if c.spans[a as usize].area == c.spans[i].area => Some(a as usize),
        _ => None,
    };
    for lz in 0..c.side {
        let row = c.cell_start[(lz * c.side) as usize] as usize
            ..c.cell_start[((lz + 1) * c.side) as usize] as usize;
        let mut sweeps = vec![Sweep::default()];
        below.clear();
        below.resize(next as usize, 0u32);
        for i in row.clone() {
            let con = c.spans[i].con;
            let mut sweep = same(i, con[0]).map_or(0, |a| reg[a]);
            if sweep == 0 {
                sweep = sweeps.len() as u32;
                sweeps.push(Sweep::default());
            }
            if let Some(a) = same(i, con[3]) {
                let nr = reg[a];
                let sw = &mut sweeps[sweep as usize];
                if nr != 0 && (sw.nei == 0 || sw.nei == nr) {
                    sw.nei = nr;
                    sw.ns += 1;
                    below[nr as usize] += 1;
                } else if nr != 0 {
                    sw.nei = NULL_NEI;
                }
            }
            reg[i] = sweep;
        }
        for sw in sweeps.iter_mut().skip(1) {
            let joins = sw.nei != 0 && sw.nei != NULL_NEI && below[sw.nei as usize] == sw.ns;
            sw.id = match joins {
                true => sw.nei,
                false => {
                    next += 1;
                    next - 1
                }
            };
        }
        for r in &mut reg[row] {
            *r = sweeps[*r as usize].id;
        }
    }
    (reg, next)
}

pub(super) struct Regions {
    base: usize,
    of: Vec<Option<u32>>,
}

impl Regions {
    pub fn new(compact: &Compact, reg: &[u32]) -> Self {
        let mut of = vec![None; compact.stored];
        for (s, &r) in compact.spans.iter().zip(reg) {
            of[s.span.index as usize - compact.base] = Some(r);
        }
        Self {
            base: compact.base,
            of,
        }
    }

    pub fn get(&self, index: usize) -> Option<u32> {
        *self.of.get(index.checked_sub(self.base)?)?
    }
}
