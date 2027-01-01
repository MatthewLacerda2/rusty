//! stored-format: `cache/pipelines/plants/<hash>`, a plant's shape for rays or its map's mean
//!
//! Named by what it was made of, so a second start reads it back, and one of something edited
//! is never found.

use std::path::Path;

use glam::Vec3;

use super::make::{Grown, Source};
use rusty_asset::sidecar::meta_path;
use rusty_core::hash::{content, Content};
use rusty_lighting::plant::{Shape, Tint};

/// Goes up when the same mesh or map gives another shape or mean.
const MAKER: u32 = 1;

pub(super) fn shape(folder: Option<&Path>, source: &Source) -> Grown {
    let Some(folder) = folder else {
        return Grown::of(source);
    };
    let mut hash = hash(b"shape");
    hash.write(bytemuck::cast_slice(&source.vertices));
    for (part, run) in &source.runs {
        hash.write(&[*part as u8]);
        hash.write(&(run.end - run.start).to_le_bytes());
        let corners = &source.indices[run.start as usize..run.end as usize];
        hash.write(bytemuck::cast_slice(corners));
    }
    let name = format!("{:016x}", hash.finish());
    let held = read(&folder.join(&name)).and_then(|words| unpacked(&words));
    held.unwrap_or_else(|| {
        let grown = Grown::of(source);
        write(folder, &name, &packed(&grown));
        grown
    })
}

pub(super) fn mean(folder: Option<&Path>, tint: &Tint) -> Option<Vec3> {
    let file = tint.map.file()?;
    let Some(folder) = folder else {
        return tint.mean();
    };
    let mut hash = hash(b"mean");
    hash.write(&std::fs::read(&file).ok()?);
    hash.write(&std::fs::read(meta_path(&file)).unwrap_or_default());
    hash.write(&tint.cutoff.map_or([255; 4], f32::to_le_bytes));
    let name = format!("{:016x}", hash.finish());
    let held = read(&folder.join(&name)).and_then(|words| {
        let mean: [u32; 3] = words.try_into().ok()?;
        Some(Vec3::from(mean.map(f32::from_bits)))
    });
    held.or_else(|| {
        let mean = tint.mean()?;
        write(folder, &name, &mean.to_array().map(f32::to_bits));
        Some(mean)
    })
}

fn hash(what: &[u8]) -> Content {
    let mut hash = Content::default();
    hash.write(what);
    hash.write(&MAKER.to_le_bytes());
    hash
}

/// The words, then their hash: a file cut short, or not ours, is made again.
fn write(folder: &Path, name: &str, words: &[u32]) {
    let mut bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
    bytes.extend(content(&bytes).to_le_bytes());
    let written = std::fs::create_dir_all(folder)
        .and_then(|()| rusty_core::fs::write_cache(&folder.join(name), &bytes));
    if let Err(e) = written {
        log::info!("[Render] a plant's shape for rays is not kept: {e}");
    }
}

fn read(file: &Path) -> Option<Vec<u32>> {
    let bytes = std::fs::read(file).ok()?;
    let (words, hash) = bytes.split_last_chunk::<8>()?;
    let whole = content(words) == u64::from_le_bytes(*hash);
    let words = words.chunks_exact(4).map(|w| {
        let word = w.try_into().expect("four bytes");
        u32::from_le_bytes(word)
    });
    whole.then(|| words.collect())
}

fn packed(grown: &Grown) -> Vec<u32> {
    let Grown { shape, runs } = grown;
    let counts = [shape.corners.len(), shape.triangles.len(), runs.len()];
    let mut words: Vec<u32> = counts.map(|n| n as u32).to_vec();
    words.extend(
        shape
            .corners
            .iter()
            .flat_map(|c| c.to_array())
            .map(f32::to_bits),
    );
    words.extend(shape.triangles.iter().flatten());
    for (area, [white, painted]) in runs {
        let colours = white.to_array().into_iter().chain(painted.to_array());
        words.extend(std::iter::once(*area).chain(colours).map(f32::to_bits));
    }
    words
}

fn unpacked(words: &[u32]) -> Option<Grown> {
    let (&[corners, triangles, runs], words) = words.split_first_chunk::<3>()?;
    let (at, words) = words.split_at_checked(corners as usize * 3)?;
    let (faces, sums) = words.split_at_checked(triangles as usize * 3)?;
    let float = |w: &[u32], i: usize| f32::from_bits(w[i]);
    let vec = |w: &[u32], i: usize| Vec3::new(float(w, i), float(w, i + 1), float(w, i + 2));
    (sums.len() == runs as usize * 7 && faces.iter().all(|&i| i < corners)).then(|| Grown {
        shape: Shape {
            corners: at.chunks_exact(3).map(|w| vec(w, 0)).collect(),
            triangles: faces.chunks_exact(3).map(|w| [w[0], w[1], w[2]]).collect(),
        },
        runs: (sums.chunks_exact(7))
            .map(|w| (float(w, 0), [vec(w, 1), vec(w, 4)]))
            .collect(),
    })
}

#[cfg(test)]
#[path = "kept_tests.rs"]
mod tests;
