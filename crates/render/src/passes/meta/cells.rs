//! Where each triangle is drawn: a square cell of its own, its samples at texel centres.

use std::ops::Range;

use rusty_lighting::lightmap::{sample_count, Corner, Sheet};

/// Texels a side; every cell fits in one.
pub(super) const PAGE: u32 = 1024;

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Vertex {
    pub cell: [f32; 2],
    pub position: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub color: [u8; 4],
}

#[derive(Clone, Copy, Debug)]
struct Cell {
    sheet: usize,
    /// Its first sample in the sheet.
    first: u32,
    side: u32,
    at: [u32; 2],
}

#[derive(Default)]
pub(super) struct Page {
    pub vertices: Vec<Vertex>,
    /// Each sheet drawn here and its vertices.
    pub draws: Vec<(usize, Range<u32>)>,
    cells: Vec<Cell>,
}

/// Texels a triangle is moved by, so the texel centres on its third edge lie inside it: each
/// samples a third of the way into its part.
const INSET: f32 = 1.0 / 6.0;

fn vertex(corner: &Corner, [x, y]: [f32; 2]) -> Vertex {
    let clip = |texels: f32| (texels + INSET) / PAGE as f32 * 2.0 - 1.0;
    Vertex {
        cell: [clip(x), -clip(y)],
        position: corner.position.to_array(),
        normal: corner.normal.to_array(),
        uv: corner.uv.to_array(),
        color: corner.color,
    }
}

impl Page {
    fn add(&mut self, cell: Cell, [a, b, c]: &[Corner; 3]) {
        let [x, y] = cell.at.map(|c| c as f32);
        let side = cell.side as f32;
        let from = self.vertices.len() as u32;
        let corners = [(a, [x, y]), (b, [x + side, y]), (c, [x, y + side])];
        self.vertices.extend(corners.map(|(c, at)| vertex(c, at)));
        match self.draws.last_mut().filter(|d| d.0 == cell.sheet) {
            Some((_, range)) => range.end = from + 3,
            None => self.draws.push((cell.sheet, from..from + 3)),
        }
        self.cells.push(cell);
    }

    /// `found((sheet, sample), texel)` for all it holds.
    pub fn each_sample(&self, mut found: impl FnMut((usize, usize), usize)) {
        for c in &self.cells {
            let mut sample = c.first as usize;
            for j in 0..c.side {
                for i in 0..c.side - j {
                    let texel = (c.at[1] + j) * PAGE + c.at[0] + i;
                    found((c.sheet, sample), texel as usize);
                    sample += 1;
                }
            }
        }
    }
}

/// Shelves, each sheet's largest triangles first, one page after another.
pub(super) fn pages(sheets: &[Sheet]) -> impl Iterator<Item = Page> + '_ {
    let mut cells = (sheets.iter().enumerate())
        .flat_map(|(sheet, s)| in_order(s).map(move |(t, first)| (sheet, t, first)))
        .peekable();
    std::iter::from_fn(move || {
        cells.peek()?;
        let (mut page, mut x, mut y, mut tall) = (Page::default(), 0, 0, 0);
        while let Some(&(sheet, t, first)) = cells.peek() {
            let side = sheets[sheet].sides[t];
            if x + side > PAGE {
                (x, y, tall) = (0, y + tall, 0);
            }
            if y + side > PAGE {
                break;
            }
            let at = [x, y];
            let cell = Cell {
                sheet,
                first,
                side,
                at,
            };
            page.add(cell, &sheets[sheet].corners[t]);
            (x, tall) = (x + side, tall.max(side));
            cells.next();
        }
        Some(page)
    })
}

/// Each triangle and its first sample.
fn in_order(sheet: &Sheet) -> impl Iterator<Item = (usize, u32)> {
    let mut first = 0;
    let place = |(t, &side): (usize, &u32)| {
        let at = first;
        first += sample_count(side);
        (side, t, at)
    };
    let mut all: Vec<(u32, usize, u32)> = sheet.sides.iter().enumerate().map(place).collect();
    all.sort_by_key(|&(side, t, _)| (std::cmp::Reverse(side), t));
    all.into_iter().map(|(_, t, at)| (t, at))
}
