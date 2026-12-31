use std::sync::Mutex;

use super::inside;
use crate::placement::occupancy::{spans, Occupancy, Solid};

/// The solid cells of a level, bottom up in each column.
#[derive(Clone)]
pub(super) struct Columns {
    pub frame: Occupancy,
    first: Vec<u32>,
    runs: Vec<(u32, u32)>,
}

impl Columns {
    pub fn of(frame: Occupancy, solids: &[Solid]) -> Self {
        let [nx, _, nz] = frame.dims;
        let mut all: Vec<(u32, u32, u32)> = Vec::new();
        let parts = Mutex::new(&mut all);
        super::share(solids.chunks(256).collect(), |some: &[Solid]| {
            let mut own = Vec::new();
            for solid in some {
                let mut take = |x: usize, z: usize, (y0, y1): (usize, usize)| {
                    let run = ((z * nx + x) as u32, y0 as u32, y1 as u32);
                    if own.last() != Some(&run) {
                        own.push(run);
                    }
                };
                spans(&frame, solid, &mut take);
                if !solid.convex {
                    inside::runs(&frame, solid, take);
                }
            }
            parts
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .append(&mut own);
        });
        sort(&mut all);
        let mut first = Vec::with_capacity(nx * nz + 1);
        let mut runs: Vec<(u32, u32)> = Vec::new();
        for (column, y0, y1) in all {
            while first.len() <= column as usize {
                first.push(runs.len() as u32);
            }
            let own = runs.len() > first[column as usize] as usize;
            match runs.last_mut().filter(|r| own && y0 <= r.1 + 1) {
                Some(run) => run.1 = run.1.max(y1),
                None => runs.push((y0, y1)),
            }
        }
        first.resize(nx * nz + 1, runs.len() as u32);
        Self { frame, first, runs }
    }

    pub fn runs(&self, column: usize) -> &[(u32, u32)] {
        &self.runs[self.first[column] as usize..self.first[column + 1] as usize]
    }
}

/// On every core: a city's runs are tens of millions.
fn sort<T: Ord + Send>(all: &mut [T]) {
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let part = all.len().div_ceil(threads).max(1);
    super::share(all.chunks_mut(part).collect(), |some: &mut [T]| {
        some.sort_unstable()
    });
    // It finds the sorted parts and only merges them.
    all.sort();
}
