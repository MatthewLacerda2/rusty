//! A panorama's L2 SH light, memoised by path, digest and import settings, failures too.
//! Held, reading no file, until the write log names its file, sidecar or source.

use std::f32::consts::PI;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use glam::Vec3;

use crate::Sh9;
use rusty_asset::convert::{source_digest, Seen};
use rusty_asset::sidecar::{meta_path, TextureSettings, TextureType};
use rusty_asset::texture_import::{self, Texels, TextureKind};
use rusty_asset::MapRef;
use rusty_core::color::{luminance, srgb_to_linear};
use rusty_core::fs::freshness::Freshness;
use rusty_core::fs::written::Stale;
use rusty_core::project;

const KEPT: usize = 2 * crate::MOST_SKIES;

type Key = (PathBuf, u64, TextureSettings);

/// Light, and whether decoded from sRGB.
type Light = (Sh9, bool);

struct Remembered {
    freshness: Freshness,
    project: u64,
    answers: Vec<(String, String, String, Option<Light>)>,
}

/// Locked `remembered` first, then `projected`.
struct Memo {
    projected: Mutex<Vec<(Key, Option<Light>)>>,
    remembered: Mutex<Option<Remembered>>,
    #[cfg(test)]
    decodes: std::sync::atomic::AtomicUsize,
}

impl Memo {
    const fn new() -> Self {
        Self {
            projected: Mutex::new(Vec::new()),
            remembered: Mutex::new(None),
            #[cfg(test)]
            decodes: std::sync::atomic::AtomicUsize::new(0),
        }
    }
}

#[cfg(not(test))]
static MEMO: Memo = Memo::new();
#[cfg(test)]
thread_local! {
    static MEMO: Memo = const { Memo::new() };
}

fn with_memo<R>(f: impl FnOnce(&Memo) -> R) -> R {
    #[cfg(not(test))]
    return f(&MEMO);
    #[cfg(test)]
    MEMO.with(f)
}

impl Remembered {
    fn new() -> Self {
        Self {
            freshness: Freshness::new(),
            project: project::moves(),
            answers: Vec::new(),
        }
    }

    fn refresh(&mut self) {
        if self.project != project::moves() {
            *self = Self::new();
            return;
        }
        let changes = self
            .freshness
            .poll_with(|p| std::path::Path::new(p).exists());
        if changes.stale.is_empty() {
            return;
        }
        let stale = Stale::new(changes.stale);
        self.answers.retain(|(path, file, meta, _)| {
            !(stale.matches(path) || stale.matches(file) || stale.matches(meta))
        });
        self.freshness.forget_misses_where(|p| stale.matches(p));
    }
}

pub(super) fn radiance(path: &str) -> Option<Sh9> {
    with_memo(|memo| light_in(memo, path)).map(|(sh, _)| sh)
}

pub(crate) fn decodes_srgb(path: &str) -> bool {
    with_memo(|memo| light_in(memo, path)).is_some_and(|(_, srgb)| srgb)
}

fn light_in(memo: &Memo, path: &str) -> Option<Light> {
    let mut remembered = memo.remembered.lock().unwrap_or_else(|e| e.into_inner());
    let remembered = remembered.get_or_insert_with(Remembered::new);
    remembered.refresh();
    if let Some((.., sh)) = remembered.answers.iter().find(|(p, ..)| p == path) {
        return *sh;
    }
    if remembered.freshness.is_miss(path) {
        return None;
    }
    let Some((file, sh)) = projected(memo, path) else {
        remembered.freshness.miss(path);
        return None;
    };
    if remembered.answers.len() == KEPT {
        remembered.answers.remove(0);
    }
    let meta = meta_path(&file).to_string_lossy().into_owned();
    let file = file.to_string_lossy().into_owned();
    remembered.answers.push((path.to_string(), file, meta, sh));
    sh
}

fn projected(memo: &Memo, path: &str) -> Option<(PathBuf, Option<Light>)> {
    let key = key(path)?;
    let mut kept = memo.projected.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, sh)) = kept.iter().find(|(k, _)| *k == key) {
        return Some((key.0.clone(), *sh));
    }
    let sh = counted_decode(memo, &key);
    let file = key.0.clone();
    keep(&mut kept, key, sh);
    Some((file, sh))
}

/// Decodes unlocked, so the frame waits on neither.
pub(crate) fn prepare(path: &str) -> bool {
    with_memo(|memo| prepare_in(memo, path))
}

fn prepare_in(memo: &Memo, path: &str) -> bool {
    let Some(key) = key(path) else {
        return false;
    };
    let lock = || memo.projected.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, sh)) = lock().iter().find(|(k, _)| *k == key) {
        return sh.is_some();
    }
    let sh = counted_decode(memo, &key);
    keep(&mut lock(), key, sh);
    sh.is_some()
}

fn key(path: &str) -> Option<Key> {
    let file = MapRef::from(path).file()?;
    let Seen::Read(digest) = source_digest(&file) else {
        return None;
    };
    let settings = rusty_asset::sidecar::texture(&file);
    Some((file, digest, settings))
}

fn keep(kept: &mut Vec<(Key, Option<Light>)>, key: Key, sh: Option<Light>) {
    kept.retain(|((f, _, _), _)| *f != key.0);
    if kept.len() == KEPT {
        kept.remove(0);
    }
    kept.push((key, sh));
}

fn counted_decode(memo: &Memo, key: &Key) -> Option<Light> {
    #[cfg(test)]
    memo.decodes
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let _ = memo; // counted only in tests
    decode(&key.0, &key.2)
}

/// Test hook.
pub(crate) fn is_projected(path: &str) -> bool {
    let Some(key) = key(path) else {
        return false;
    };
    with_memo(|memo| {
        let kept = memo.projected.lock().unwrap_or_else(|e| e.into_inner());
        kept.iter().any(|(k, _)| *k == key)
    })
}

fn decode(file: &Path, settings: &TextureSettings) -> Option<Light> {
    let loaded = texture_import::load(file, settings, TextureKind::Colour, false)?;
    let Texels::Image(image) = loaded.texels else {
        return None;
    };
    let size = (image.width(), image.height());
    if !texture_import::is_hdr(image.color()) {
        // As the sky pass samples it.
        let srgb = !texture_import::is_linear(settings);
        let rgba = image.to_rgba8();
        return Some((project(size, bytes(rgba.as_raw(), srgb)), srgb));
    }
    let top = match settings.texture_type {
        TextureType::Default => f32::MAX,
        TextureType::NormalMap | TextureType::SingleChannel => 1.0,
    };
    let floats = image.into_rgb32f();
    let texels = floats
        .pixels()
        .map(|p| Vec3::from(p.0).min(Vec3::splat(top)));
    Some((project(size, texels.map(capped)), false))
}

/// Luminance before the exposure: uncapped, a sun disc lights twice, and rings.
pub const AMBIENT_TEXEL_CAP: f32 = 1000.0;

fn capped(rgb: Vec3) -> Vec3 {
    let luminance = luminance(rgb);
    match luminance > AMBIENT_TEXEL_CAP {
        true => rgb * (AMBIENT_TEXEL_CAP / luminance),
        false => rgb,
    }
}

pub(super) fn bytes(rgba: &[u8], srgb: bool) -> impl Iterator<Item = Vec3> + '_ {
    let table: [f32; 256] = std::array::from_fn(|b| match srgb {
        true => srgb_to_linear(b as u8),
        false => b as f32 / 255.0,
    });
    rgba.chunks_exact(4)
        .map(move |p| Vec3::from([p[0], p[1], p[2]].map(|b| table[b as usize])))
}

#[cfg(test)]
pub(super) fn decodes() -> usize {
    with_memo(|memo| memo.decodes.load(std::sync::atomic::Ordering::Relaxed))
}

/// L2 needs far fewer rows, and summing blocks is cheap.
const ROWS: u32 = 128;

pub(super) fn project((w, h): (u32, u32), texels: impl Iterator<Item = Vec3>) -> Sh9 {
    let side = (h / ROWS).max(1);
    let gw = w.div_ceil(side);
    let mut sh = Sh9::zero();
    for (i, (rgb, weight)) in blocks((w, h), texels, side).into_iter().enumerate() {
        let (bx, by) = (i as u32 % gw, i as u32 / gw);
        let centre = |b: u32, n: u32| ((b * side) as f32 + ((b + 1) * side).min(n) as f32) * 0.5;
        let theta = centre(by, h) / h as f32 * PI;
        let phi = centre(bx, w) / w as f32 * 2.0 * PI - PI;
        let (st, ct) = theta.sin_cos();
        let dir = Vec3::new(st * phi.cos(), ct, st * phi.sin());
        if weight > 0.0 {
            sh.add_sample(dir, rgb / weight, weight);
        }
    }
    sh
}

fn blocks((w, h): (u32, u32), texels: impl Iterator<Item = Vec3>, side: u32) -> Vec<(Vec3, f32)> {
    let (gw, gh) = (w.div_ceil(side), h.div_ceil(side));
    // A texel's solid angle: 2π/w of its row's `cos θ` span; a constant image projects exactly.
    let band = |y: u32| (y as f32 / h as f32 * PI).cos();
    let rows: Vec<f32> = (0..h)
        .map(|y| (band(y) - band(y + 1)) * 2.0 * PI / w as f32)
        .collect();
    let mut blocks = vec![(Vec3::ZERO, 0.0f32); (gw * gh) as usize];
    for (i, rgb) in texels.enumerate() {
        let (x, y) = (i as u32 % w, i as u32 / w);
        let block = &mut blocks[((y / side) * gw + x / side) as usize];
        let weight = rows[y as usize];
        block.0 += rgb * weight;
        block.1 += weight;
    }
    blocks
}

#[cfg(test)]
#[path = "hdr_tests.rs"]
mod hdr_tests;
#[cfg(test)]
#[path = "panorama_tests.rs"]
mod tests;
