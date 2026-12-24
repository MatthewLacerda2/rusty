//! Several scenes bind as one array per kind (`compose`), so draws and SSR hits read any
//! page by index. A copied-in part is re-copied from the bound array, never re-read, and
//! leaves the cache.

use std::rc::Rc;

use super::compose::{compose, size, Composed, Slot, Source};
use super::load::Kind;
use super::upload::{fits, LightmapArray};
use super::{Entry, Lightmaps, PageInfo, PartLists};
use crate::gpu::ops::Writes;

/// A part in the bound arrays: its lists, its first layer, and which kinds were copied in.
#[derive(Clone, Debug)]
pub(super) struct Held {
    pub lists: [Vec<String>; 3],
    pub at: u32,
    pub placed: [bool; 3],
    pub edge: u32,
    pub layers: [u32; 3],
    pub levels: [u32; 3],
}

const KINDS: [Kind; 3] = [Kind::Colour, Kind::Direction, Kind::Mask];

impl Lightmaps {
    #[cfg(test)]
    pub(crate) fn bind_parts(
        &mut self,
        device: &wgpu::Device,
        writes: Writes,
        parts: &[PartLists<'_>],
    ) -> bool {
        self.bind_fading(device, writes, parts, parts.len())
    }

    /// Whether the arrays changed; `parts` in page order. Past the first `live`, only what
    /// fits and is already on the GPU binds.
    pub(crate) fn bind_fading(
        &mut self,
        device: &wgpu::Device,
        writes: Writes,
        parts: &[PartLists<'_>],
        live: usize,
    ) -> bool {
        let rewritten = self.drop_rewritten();
        for part in parts {
            self.land(device, writes, *part);
        }
        let fresh = std::mem::take(&mut self.fresh);
        let same = self.live == live
            && self.bound.len() == parts.len()
            && self
                .bound
                .iter()
                .zip(parts)
                .all(|(b, p)| b.iter().zip(p).all(|(b, l)| b == l));
        if same && !rewritten && !fresh {
            return false;
        }
        self.bound = parts.iter().map(|p| p.map(|l| l.to_vec())).collect();
        self.live = live;
        match parts {
            [one] if !self.holds(one) => self.bind_one(device, writes, *one) || !same,
            _ => self.bind_many(device, writes, parts, live) || !same,
        }
    }

    fn bind_many(
        &mut self,
        device: &wgpu::Device,
        writes: Writes,
        parts: &[PartLists<'_>],
        live: usize,
    ) -> bool {
        let bc = device
            .features()
            .contains(wgpu::Features::TEXTURE_COMPRESSION_BC);
        let mut sources: Vec<[Option<Source>; 3]> = Vec::new();
        for (i, part) in parts.iter().enumerate() {
            let read = i < live;
            sources.push([0, 1, 2].map(|k| self.source(device, writes, (part, k), bc, read)));
        }
        // Another shape than its colour pages stays out.
        for (kinds, part) in sources.iter_mut().zip(parts) {
            let count = part[0].len() as u32;
            if kinds[0].as_ref().is_some_and(|c| c.layers != count) {
                kinds[0] = None;
            }
            let colour = kinds[0].as_ref().map(|c| (c.edge, c.layers));
            for kind in &mut kinds[1..] {
                if kind.as_ref().map(|s| (s.edge, s.layers)) != colour {
                    *kind = None;
                }
            }
        }
        let kept = admitted(&device.limits(), parts, &sources, live);
        let (parts, sources) = (&parts[..kept], &sources[..kept]);
        let edge = edge_of(sources);
        let mut arrays: [Option<Rc<LightmapArray>>; 3] = Default::default();
        let mut placed: Vec<[bool; 3]> = vec![[false; 3]; parts.len()];
        for k in 0..3 {
            let Some(Composed {
                array,
                placed: done,
            }) = compose_kind(device, writes, (parts, sources), k, edge)
            else {
                continue;
            };
            arrays[k] = Some(array);
            done.iter().enumerate().for_each(|(i, &p)| placed[i][k] = p);
        }
        if arrays[0].is_none() {
            arrays = Default::default();
            placed.iter_mut().for_each(|p| *p = [false; 3]);
        }
        self.keep_composed(parts, sources, placed, edge);
        let [current, directions, masks] = arrays;
        (self.current, self.directions, self.masks) = (current, directions, masks);
        true
    }

    fn source(
        &mut self,
        device: &wgpu::Device,
        writes: Writes,
        (part, k): (&PartLists<'_>, usize),
        bc: bool,
        read: bool,
    ) -> Option<Source> {
        let list = part[k];
        if list.is_empty() {
            return None;
        }
        let bound = [&self.current, &self.directions, &self.masks][k].clone();
        let held = self.held.iter().find(|h| h.lists[k] == list && h.placed[k]);
        if let (Some(held), Some(array)) = (held, bound) {
            return Some(Source {
                array,
                first: held.at,
                edge: held.edge,
                layers: held.layers[k],
                levels: held.levels[k],
            });
        }
        if !read && !matches!(self.cache.get(list), Some(Entry::Ready(_))) {
            return None;
        }
        let array = self.array(device, writes, list, KINDS[k], bc)?;
        Some(Source::of(array))
    }

    fn holds(&self, part: &PartLists<'_>) -> bool {
        let held = |h: &Held| h.placed[0] && h.lists[0] == part[0];
        !part[0].is_empty() && self.held.iter().any(held)
    }

    fn keep_composed(
        &mut self,
        parts: &[PartLists<'_>],
        sources: &[[Option<Source>; 3]],
        placed: Vec<[bool; 3]>,
        edge: u32,
    ) {
        let mut at = 0;
        let mut held = Vec::with_capacity(parts.len());
        let mut pages = Vec::new();
        for ((part, kinds), done) in parts.iter().zip(sources).zip(placed) {
            let count = part[0].len();
            let scale = kinds[0]
                .as_ref()
                .map_or(1.0, |c| c.edge as f32 / edge as f32);
            let info = PageInfo {
                scale,
                directional: done[1],
            };
            pages.extend(std::iter::repeat_n(done[0].then_some(info), count));
            // Copied in: kept once.
            for (list, _) in part.iter().zip(done).filter(|(_, d)| *d) {
                self.cache.remove(*list);
            }
            let of = |f: fn(&Source) -> u32| [0, 1, 2].map(|k| kinds[k].as_ref().map_or(0, f));
            held.push(Held {
                lists: part.map(|l| l.to_vec()),
                at,
                placed: done,
                edge: kinds[0].as_ref().map_or(0, |c| c.edge),
                layers: of(|s| s.layers),
                levels: of(|s| s.levels),
            });
            at += count as u32;
        }
        self.held = held;
        self.set_pages(pages);
    }
}

fn slots(parts: &[PartLists<'_>], sources: &[[Option<Source>; 3]], k: usize) -> Vec<Slot> {
    let mut at = 0;
    let slot = |(part, kinds): (&PartLists<'_>, &[Option<Source>; 3])| {
        let slot = Slot {
            at,
            pages: part[0].len() as u32,
            source: kinds[k].clone(),
        };
        at += slot.pages;
        slot
    };
    parts.iter().zip(sources).map(slot).collect()
}

fn edge_of(sources: &[[Option<Source>; 3]]) -> u32 {
    let edges = sources.iter().filter_map(|s| s[0].as_ref().map(|c| c.edge));
    edges.max().unwrap_or(1)
}

/// Every live part, then those pushing no array past its caps.
fn admitted(
    limits: &wgpu::Limits,
    parts: &[PartLists<'_>],
    sources: &[[Option<Source>; 3]],
    live: usize,
) -> usize {
    let room = |n: usize, k: usize| {
        let (parts, sources) = (&parts[..n], &sources[..n]);
        let edge = edge_of(sources);
        size(&slots(parts, sources, k), edge)
            .is_none_or(|s| fits(limits, edge, s.layers as usize, s.bytes).is_ok())
    };
    let harmless = |n: &usize| (0..3).all(|k| room(*n, k) || !room(live, k));
    let more = (live + 1..=parts.len()).take_while(harmless);
    more.last().unwrap_or(live)
}

fn compose_kind(
    device: &wgpu::Device,
    writes: Writes,
    (parts, sources): (&[PartLists<'_>], &[[Option<Source>; 3]]),
    k: usize,
    edge: u32,
) -> Option<Composed> {
    let slots = slots(parts, sources, k);
    let fill = (KINDS[k] == Kind::Mask).then_some(u8::MAX);
    compose(device, writes, &slots, edge, fill)
        .inspect_err(|e| log::warn!("[Lightmap] cannot bind the loaded scenes' pages: {e}"))
        .ok()
        .flatten()
}

#[cfg(test)]
#[path = "parts_back_tests.rs"]
mod back_tests;
#[cfg(test)]
#[path = "parts_tests.rs"]
mod tests;
