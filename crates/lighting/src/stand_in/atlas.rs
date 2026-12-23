//! The atlas: what the piece looks like behind each texel of its stand-in, before any light.

use glam::{Vec2, Vec3};

use rusty_asset::lightmap_page::encode_bc6h;
use rusty_asset::texture_import::bc7_srgb_level;
use rusty_scene::lighting::page::all_levels;
use rusty_scene::streaming::Atlas;

use super::source::Source;
use super::{Geometry, StandInSettings};
use crate::lightmap::{
    fill_rest, rasterize_surface, run_pool, BakeProgress, BakeScene, Drawn, Surface, TexelPoint,
};

/// Samples along a texel's side, fewer past `MAX_SAMPLED`: a lamp is smaller than a texel.
const SAMPLES: u32 = 4;
/// Samples along the atlas's side.
const MAX_SAMPLED: u32 = 2048;

/// `geometry` is [`geometry`](super::geometry)'s of `piece` with the same `settings`. The same
/// bytes on any thread count; `None` once cancelled.
pub fn atlas(
    piece: &BakeScene,
    geometry: &Geometry,
    settings: &StandInSettings,
    threads: usize,
    progress: &BakeProgress,
) -> Option<Atlas> {
    let edge = settings.edge();
    let [base, emission] = pages(piece, geometry, edge, threads, progress)?;
    let glows = emission.iter().any(|e| e.max_element() > 0.0);
    let stop = || progress.is_cancelled();
    let emission = match glows {
        true => Some(encode_bc6h(edge, &all_levels(&emission, edge), threads, &stop)?.levels),
        false => None,
    };
    let base = all_levels(&base, edge);
    let level = |(l, texels): (usize, &Vec<Vec3>)| bc7_srgb_level(edge >> l, texels, threads);
    let base = base.iter().enumerate().map(level).collect();
    (!stop()).then_some(Atlas {
        edge,
        base,
        emission,
    })
}

fn pages(
    piece: &BakeScene,
    geometry: &Geometry,
    edge: u32,
    threads: usize,
    progress: &BakeProgress,
) -> Option<[Vec<Vec3>; 2]> {
    let per = (MAX_SAMPLED / edge).clamp(1, SAMPLES);
    let positions: Vec<Vec3> = geometry.vertices.iter().map(|v| v.position).collect();
    let normals: Vec<Vec3> = geometry.vertices.iter().map(|v| v.normal).collect();
    let uvs: Vec<Vec2> = geometry.vertices.iter().map(|v| v.uv).collect();
    let surface = Surface {
        positions: &positions,
        normals: &normals,
        uvs: &uvs,
        indices: &geometry.indices,
    };
    let points = rasterize_surface(&surface, edge * per, edge * per);
    let source = Source::new(piece, geometry);
    let look = |_, _, batch: &[TexelPoint]| -> Vec<Drawn> {
        let one = |p: &TexelPoint| source.drawn(p.position, p.tri());
        batch.iter().map(one).collect()
    };
    let finish =
        |_, points: Vec<TexelPoint>, drawn: Vec<Drawn>| averaged(&points, &drawn, edge, per);
    run_pool(vec![points], threads, progress, look, finish)?.pop()
}

fn averaged(points: &[TexelPoint], drawn: &[Drawn], edge: u32, per: u32) -> [Vec<Vec3>; 2] {
    let count = (edge * edge) as usize;
    let mut pages = [vec![Vec3::ZERO; count], vec![Vec3::ZERO; count]];
    let mut taken = vec![0u32; count];
    for (p, drawn) in points.iter().zip(drawn) {
        let (x, y) = (p.index % (edge * per), p.index / (edge * per));
        let at = (y / per * edge + x / per) as usize;
        taken[at] += 1;
        for (page, colour) in pages.iter_mut().zip(drawn) {
            page[at] += *colour;
        }
    }
    let filled: Vec<bool> = taken.iter().map(|&n| n > 0).collect();
    for page in &mut pages {
        for (texel, &n) in page.iter_mut().zip(&taken) {
            *texel /= n.max(1) as f32;
        }
        // So no mip reads the empty background.
        fill_rest(page, &filled, edge);
    }
    pages
}
