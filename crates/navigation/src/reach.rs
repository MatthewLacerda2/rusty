//! Reachable: the **main floor** (largest area no elevated top), the areas holding `starts`, and
//! what links lead to. An area is an island of polygons; a span of a bake's (`baked_spans`), the
//! polygon's under it.
//!
//! An **elevated top** lies over [`COVERED`] of another area's spans, that area holding
//! [`COMPARABLE`] of its count: size alone would pick a roof.

use std::collections::VecDeque;

use glam::Vec3;

use super::{cores, NavigationGraph, SpanGrid, SpanRef};
use rusty_core::collections::Map;

pub const COVERED: f32 = 0.5;
/// A tiny pocket below never lifts a floor.
pub const COMPARABLE: f32 = 0.25;

impl NavigationGraph {
    pub fn reachable_spans(&self, spans: &SpanGrid, starts: &[Vec3]) -> Vec<bool> {
        let (area, sizes) = self.walk_areas(spans);
        self.reachable_spans_in(spans, (&area, &sizes), starts)
    }

    /// `area`, `sizes` as [`Self::walk_areas`] gives them.
    pub fn reachable_spans_in(
        &self,
        spans: &SpanGrid,
        (area, sizes): (&[u32], &[usize]),
        starts: &[Vec3],
    ) -> Vec<bool> {
        let islands = self.island_map().map_or(0, |m| m.count());
        let walking = islands.min(sizes.len());
        let mut seed = vec![false; walking];
        if let Some(main) = main_floor(spans, area, &sizes[..walking]) {
            seed[main] = true;
        }
        if let Some(map) = self.island_map() {
            for r in starts.iter().filter_map(|&p| self.snap(p)) {
                if let Some(i) = map.of(r).filter(|&i| (i as usize) < walking) {
                    seed[i as usize] = true;
                }
            }
        }
        let mut queue: VecDeque<u32> = (0..walking as u32).filter(|&a| seed[a as usize]).collect();
        let exits = self.island_exits(walking);
        while let Some(a) = queue.pop_front() {
            for &b in &exits[a as usize] {
                if !std::mem::replace(&mut seed[b as usize], true) {
                    queue.push_back(b);
                }
            }
        }
        area.iter()
            .map(|&a| seed.get(a as usize).copied().unwrap_or(false))
            .collect()
    }

    fn island_exits(&self, count: usize) -> Vec<Vec<u32>> {
        let mut exits = vec![Vec::new(); count];
        let Some(map) = self.island_map() else {
            return exits;
        };
        for r in self.poly_refs() {
            for m in self.poly_link_moves(r) {
                let (Some(a), Some(b)) = (map.of(r), map.of(m.to)) else {
                    continue;
                };
                if a != b
                    && (a as usize) < count
                    && (b as usize) < count
                    && !exits[a as usize].contains(&b)
                {
                    exits[a as usize].push(b);
                }
            }
        }
        exits
    }

    /// Sizes in spans; a last area past the islands holds the spans under no polygon.
    pub fn walk_areas(&self, spans: &SpanGrid) -> (Vec<u32>, Vec<usize>) {
        let Some(map) = self.island_map() else {
            return (vec![0; spans.spans.len()], vec![spans.span_count()]);
        };
        let off = map.count() as u32;
        let mut sizes = vec![0usize; off as usize + 1];
        let mut area = vec![off; spans.spans.len()];
        let polygons = self.locator();
        let island: Map<crate::PolyRef, u32> = (self.poly_refs())
            .map(|r| (r, map.of(r).unwrap_or(off)))
            .collect();
        let rows: Vec<i32> = (0..spans.height).collect();
        // Millions of lookups on a city.
        let under = cores::map(&rows, |&gz| {
            let across = (0..spans.width).flat_map(|gx| {
                let column = spans.span_range(gx, gz);
                column.map(move |i| SpanRef {
                    gx,
                    gz,
                    index: i as u32,
                })
            });
            let of = |s: SpanRef| {
                let mut at = spans.span_world(s);
                at.y = spans.surface_y(s, at.x, at.z);
                let under = polygons.poly_under(at).and_then(|r| island.get(&r));
                (s.index, under.copied().unwrap_or(off))
            };
            across.map(of).collect::<Vec<_>>()
        });
        for (index, a) in under.into_iter().flatten() {
            area[index as usize] = a;
            sizes[a as usize] += 1;
        }
        if sizes.last() == Some(&0) {
            sizes.pop();
        }
        (area, sizes)
    }
}

fn main_floor(spans: &SpanGrid, area: &[u32], sizes: &[usize]) -> Option<usize> {
    let mut covers: Map<(u32, u32), usize> = Map::default();
    for gz in 0..spans.height {
        for gx in 0..spans.width {
            let column = spans.span_range(gx, gz);
            if column.len() < 2 {
                continue;
            }
            for low in column.clone().filter(|&l| (area[l] as usize) < sizes.len()) {
                let mut over: Vec<u32> = (low + 1..column.end).map(|u| area[u]).collect();
                over.sort_unstable();
                over.dedup();
                for up in over
                    .into_iter()
                    .filter(|&u| u != area[low] && (u as usize) < sizes.len())
                {
                    *covers.entry((up, area[low])).or_default() += 1;
                }
            }
        }
    }
    let mut elevated = vec![false; sizes.len()];
    for (&(up, low), &n) in &covers {
        let (up_size, low_size) = (sizes[up as usize] as f32, sizes[low as usize] as f32);
        elevated[up as usize] |= n as f32 >= COVERED * low_size && low_size >= COMPARABLE * up_size;
    }
    let largest = |a: &usize, b: &usize| sizes[*a].cmp(&sizes[*b]).then(b.cmp(a));
    let areas = 0..sizes.len();
    (areas.clone().filter(|&a| !elevated[a]).max_by(largest)).or_else(|| areas.max_by(largest))
}

#[cfg(test)]
#[path = "reach_tests.rs"]
mod reach_tests;
