//! What a bake reads of a texture.

use std::cell::RefCell;
use std::fmt;
use std::hash::Hash;
use std::sync::Arc;

use glam::{Vec2, Vec3};
use rusty_asset::sidecar::WrapMode;
use rusty_asset::MapRef;
use rusty_core::collections::Map;

/// Colour maps are averaged in linear light; data maps (occlusion) and the alpha channel raw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MapEncoding {
    Colour,
    Data,
    Alpha,
}

pub type MapAverage<'a> = dyn Fn(&MapRef, MapEncoding) -> Option<Vec3> + 'a;

pub(super) type AlphaOf<'a> = dyn Fn(&MapRef) -> Option<Arc<AlphaMap>> + 'a;

/// How a bake reads a map's pixels; one it cannot read is white.
#[derive(Clone, Copy)]
pub struct MapReads<'a> {
    pub average: &'a MapAverage<'a>,
    pub alpha: &'a dyn Fn(&MapRef) -> Option<AlphaMap>,
}

impl<'a> MapReads<'a> {
    pub fn averages(average: &'a MapAverage<'a>) -> Self {
        let alpha = &|_: &MapRef| None;
        Self { average, alpha }
    }
}

/// `read`, called once a key.
pub(super) fn once<K: Clone + Eq + Hash, V: Clone>(read: impl Fn(&K) -> V) -> impl Fn(&K) -> V {
    let cache = RefCell::new(Map::default());
    move |key: &K| {
        let cached = cache.borrow().get(key).cloned();
        cached.unwrap_or_else(|| {
            let value = read(key);
            cache.borrow_mut().insert(key.clone(), value.clone());
            value
        })
    }
}

/// A base map's alpha, one byte a texel.
#[derive(Clone, PartialEq)]
pub struct AlphaMap {
    pub width: u32,
    pub height: u32,
    pub wrap: WrapMode,
    pub texels: Vec<u8>,
}

/// Texels a side: a larger map keeps evenly spaced ones, so its holes keep their share.
const MAX_SIDE: u32 = 1024;

/// Its texels hashed: a bake's report prints every run.
impl fmt::Debug for AlphaMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let texels = rusty_core::hash::content(&self.texels);
        write!(f, "{}x{} {:?} ", self.width, self.height, self.wrap)?;
        write!(f, "{texels:016x}")
    }
}

impl AlphaMap {
    pub fn new((w, h): (u32, u32), wrap: WrapMode, alpha: impl Fn(u32, u32) -> u8) -> Self {
        let (width, height) = (w.min(MAX_SIDE), h.min(MAX_SIDE));
        let from = |i: u32, n: u32, of: u32| {
            ((u64::from(i) * 2 + 1) * u64::from(of) / (2 * u64::from(n))) as u32
        };
        let row = |y: u32| (0..width).map(move |x| (from(x, width, w), from(y, height, h)));
        let texels = (0..height).flat_map(row).map(|(x, y)| alpha(x, y));
        Self {
            width,
            height,
            wrap,
            texels: texels.collect(),
        }
    }

    pub(super) fn at(&self, uv: Vec2) -> f32 {
        let x = texel(uv.x, self.width, self.wrap);
        let y = texel(uv.y, self.height, self.wrap);
        let i = y as usize * self.width as usize + x as usize;
        self.texels.get(i).map_or(1.0, |&a| f32::from(a) / 255.0)
    }
}

fn texel(at: f32, side: u32, wrap: WrapMode) -> u32 {
    let within = match wrap {
        WrapMode::Repeat => at - at.floor(),
        WrapMode::Clamp => at.clamp(0.0, 1.0),
        WrapMode::Mirror => {
            let turn = at - 2.0 * (at * 0.5).floor();
            turn.min(2.0 - turn)
        }
    };
    ((within * side as f32) as u32).min(side.saturating_sub(1))
}
