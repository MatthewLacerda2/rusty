//! `radius_cells = ceil(agent_radius / spacing)` rounds up, so a partly covered cell still erodes.
//! Distances come from the pre-erosion surface (one shrink, not iterated); `radius_cells == 0` is a
//! no-op. Verdicts for a rectangle depend only on pre-erosion spans within [`reach`] cells of it.

use super::super::{SpanGrid, SpanRef};
use super::columns::Columns;
use super::region::CellRect;

/// Numbers the window's spans densely: tiles keep a row's columns apart in the id space.
struct WindowIndex {
    window: CellRect,
    /// Per window cell: the first id of its column, and the dense number it maps to.
    cells: Vec<(usize, usize)>,
    len: usize,
}

impl WindowIndex {
    fn new(g: &SpanGrid, window: CellRect) -> Self {
        let mut cells = Vec::with_capacity(window.cells());
        let mut len = 0;
        for gz in window.z0..=window.z1 {
            for gx in window.x0..=window.x1 {
                let r = g.span_range(gx, gz);
                cells.push((r.start, len));
                len += r.len();
            }
        }
        Self { window, cells, len }
    }

    fn of(&self, gx: i32, gz: i32, i: usize) -> usize {
        let w = self.window;
        let cell = (gz - w.z0) as usize * w.width() as usize + (gx - w.x0) as usize;
        let (first, local) = self.cells[cell];
        local + (i - first)
    }
}

const CARDINALS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const DIAGONALS: [(i32, i32); 4] = [(1, 1), (1, -1), (-1, 1), (-1, -1)];

pub(super) fn radius_cells(agent_radius: f32, spacing: f32) -> i32 {
    ((agent_radius / spacing).ceil() as i32).max(0)
}

pub(super) fn reach(agent_radius: f32, spacing: f32) -> i32 {
    radius_cells(agent_radius, spacing) + 1
}

impl SpanGrid {
    pub(super) fn eroded_columns(&self, agent_radius: f32, region: CellRect) -> Columns {
        let radius = radius_cells(agent_radius, self.grid_spacing);
        if radius == 0 {
            return self.columns(region);
        }
        let threshold = 2 * radius as u32;
        let window = region
            .grown(reach(agent_radius, self.grid_spacing))
            .clamped(self)
            .unwrap_or(region);
        let local = WindowIndex::new(self, window);
        let dist = self.boundary_distances(&local, threshold);
        let mut out = Columns::with_capacity(region.cells());
        for gz in region.z0..=region.z1 {
            for gx in region.x0..=region.x1 {
                let range = self.span_range(gx, gz);
                let kept = range.filter(|&i| dist[local.of(gx, gz, i)] >= threshold);
                out.push_column(kept.map(|i| self.spans[i]));
            }
        }
        out
    }

    fn boundary_distances(&self, local: &WindowIndex, threshold: u32) -> Vec<u32> {
        let window = local.window;
        let mut dist = vec![u32::MAX; local.len];
        // By distance; a step costs 2 at least, so no ring grows while it is read.
        let mut rings: Vec<Vec<SpanRef>> = vec![Vec::new(); threshold as usize];
        for s in self.span_refs_in(window) {
            if CARDINALS
                .iter()
                .any(|&(dx, dz)| self.link_to(s, s.gx + dx, s.gz + dz).is_none())
            {
                dist[local.of(s.gx, s.gz, s.index as usize)] = 0;
                rings[0].push(s);
            }
        }
        for d in 0..threshold {
            for here in std::mem::take(&mut rings[d as usize]) {
                if d > dist[local.of(here.gx, here.gz, here.index as usize)] {
                    continue;
                }
                let steps = CARDINALS
                    .iter()
                    .map(|&m| (m, d + 2))
                    .chain(DIAGONALS.iter().map(|&m| (m, d + 3)));
                for ((dx, dz), nd) in steps.filter(|s| s.1 < threshold) {
                    if !window.contains(here.gx + dx, here.gz + dz) {
                        continue;
                    }
                    let Some(n) = self.neighbour(here, dx, dz) else {
                        continue;
                    };
                    let slot = &mut dist[local.of(n.gx, n.gz, n.index as usize)];
                    if nd < *slot {
                        *slot = nd;
                        rings[nd as usize].push(n);
                    }
                }
            }
        }
        dist
    }
}
