use super::columns::Columns;
use super::{NEAR, WIDE};

/// Tiles across `WIDE`.
const TILES: f32 = 16.0;

/// Per column, the cell under which its air is walled at the sides or roofed, and the one
/// under which a surface may be near.
pub(super) fn over(columns: &Columns) -> (Vec<u32>, Vec<u32>) {
    let ([nx, _, nz], cell) = (columns.frame.dims, columns.frame.cell);
    let side = (WIDE / TILES / cell).round().max(1.0) as usize;
    let top = |c: usize| columns.runs(c).last().map_or(0, |r| r.1 + 1);
    let mut tops = Tiles::of([nx.div_ceil(side), nz.div_ceil(side)]);
    for z in 0..nz {
        for x in 0..nx {
            let t = &mut tops.of[z / side * tops.size[0] + x / side];
            *t = (*t).max(top(z * nx + x));
        }
    }
    let across = side as f32 * cell;
    // What no disc of that radius fits between is walled.
    let walled = tops
        .spread(WIDE / across, u32::max)
        .spread(WIDE / across, u32::min);
    // A tile a wall runs through takes its neighbour's.
    let walled = walled.spread(2.5, u32::min);
    let near = tops.spread(NEAR / across + 1.0, u32::max);
    let up = (NEAR / cell).ceil() as u32;
    let mut out = (Vec::with_capacity(nx * nz), Vec::with_capacity(nx * nz));
    for z in 0..nz {
        for x in 0..nx {
            let t = z / side * tops.size[0] + x / side;
            out.0.push(walled.of[t].max(top(z * nx + x)));
            out.1.push(near.of[t] + up);
        }
    }
    out
}

struct Tiles {
    size: [usize; 2],
    of: Vec<u32>,
}

impl Tiles {
    fn of(size: [usize; 2]) -> Self {
        Self {
            size,
            of: vec![0; size[0] * size[1]],
        }
    }

    /// Each tile's pick over the disc about it; past the edge there is nothing.
    fn spread(&self, radius: f32, pick: impl Fn(u32, u32) -> u32 + Sync) -> Self {
        let r = radius.floor() as i64;
        let disc: Vec<(i64, i64)> = (-r..=r)
            .map(|dz| {
                (
                    dz,
                    (radius * radius - (dz * dz) as f32).sqrt().floor() as i64,
                )
            })
            .collect();
        let [w, d] = self.size.map(|n| n as i64);
        let mut out = Self::of(self.size);
        let rows: Vec<(usize, &mut [u32])> = out.of.chunks_mut(w as usize).enumerate().collect();
        super::share(rows, |(z, row)| {
            for (x, to) in row.iter_mut().enumerate() {
                let (x, z) = (x as i64, z as i64);
                let mut got = self.of[(z * w + x) as usize];
                for &(dz, half) in &disc {
                    let (z, x0, x1) = (z + dz, x - half, x + half);
                    if z < 0 || z >= d || x0 < 0 || x1 >= w {
                        got = pick(got, 0);
                    }
                    if z >= 0 && z < d {
                        let row = &self.of[(z * w) as usize..][..w as usize];
                        got = row[x0.max(0) as usize..=x1.min(w - 1) as usize]
                            .iter()
                            .fold(got, |a, &b| pick(a, b));
                    }
                }
                *to = got;
            }
        });
        out
    }
}
