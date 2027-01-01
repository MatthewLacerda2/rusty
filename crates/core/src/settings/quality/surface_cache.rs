use serde::{Deserialize, Deserializer, Serialize};

use super::MAX_RESOLUTION_DIVISOR;

/// What a preset's knob may hold.
#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub name: &'static str,
    pub least: f32,
    pub most: f32,
    whole: bool,
}

impl Span {
    pub(super) const fn count(name: &'static str, most: u32) -> Self {
        Self {
            name,
            least: 1.0,
            most: most as f32,
            whole: true,
        }
    }

    pub(super) const fn number(name: &'static str, least: f32, most: f32) -> Self {
        Self {
            name,
            least,
            most,
            whole: false,
        }
    }

    pub fn check(&self, value: f64) -> Result<(), String> {
        let (least, most) = (f64::from(self.least), f64::from(self.most));
        if (least..=most).contains(&value) && !(self.whole && value.fract() != 0.0) {
            return Ok(());
        }
        let kind = if self.whole {
            "a whole number"
        } else {
            "a number"
        };
        let Self { name, .. } = self;
        Err(format!(
            "{name} {value} is out of range: want {kind} from {least} to {most}"
        ))
    }

    fn held(&self, value: u32) -> u32 {
        value.clamp(self.least as u32, self.most as u32)
    }

    /// A count as a scene file loads it.
    pub fn read<'de, D: Deserializer<'de>>(&self, d: D) -> Result<u32, D::Error> {
        u32::deserialize(d).map(|n| self.held(n))
    }

    /// The counts a slider offers.
    pub fn counts(&self) -> std::ops::RangeInclusive<u32> {
        self.least as u32..=self.most as u32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurfaceCacheQuality {
    /// Metres along a patch of the first ring; each ring's are twice the last's.
    pub patch_size: f32,
    /// Each reaches twice as far as the last, the first `32 * patch_size` metres.
    pub rings: u32,
    /// Of a patch of the first ring a camera sees, each frame; any other traces half.
    pub rays: u32,
    /// The light is gathered on screen at the view's size over this.
    pub resolution_divisor: u32,
}

impl SurfaceCacheQuality {
    pub const PATCH_SIZE: Span = Span::number("patch_size", 0.25, 2.0);
    pub const MAX_RINGS: u32 = 6;
    pub const RINGS: Span = Span::count("rings", Self::MAX_RINGS);
    pub const RAYS: Span = Span::count("rays", 16);
    pub const RESOLUTION_DIVISOR: Span = Span::count("resolution_divisor", MAX_RESOLUTION_DIVISOR);

    /// Refuses the first number of `written`, an object of these fields, out of its range.
    pub fn check(written: &serde_json::Value) -> Result<(), String> {
        let spans = [
            Self::PATCH_SIZE,
            Self::RINGS,
            Self::RAYS,
            Self::RESOLUTION_DIVISOR,
        ];
        let number = |s: &Span| written.get(s.name).and_then(serde_json::Value::as_f64);
        (spans.iter())
            .filter_map(|s| Some((s, number(s)?)))
            .try_for_each(|(span, value)| span.check(value))
    }

    /// Clamped, a NaN to the default's.
    pub fn held_size(size: f32) -> f32 {
        let size = if size.is_nan() {
            Self::default().patch_size
        } else {
            size
        };
        size.clamp(Self::PATCH_SIZE.least, Self::PATCH_SIZE.most)
    }

    pub fn held(self) -> Self {
        Self {
            patch_size: Self::held_size(self.patch_size),
            rings: Self::RINGS.held(self.rings),
            rays: Self::RAYS.held(self.rays),
            resolution_divisor: Self::RESOLUTION_DIVISOR.held(self.resolution_divisor),
        }
    }
}

impl Default for SurfaceCacheQuality {
    fn default() -> Self {
        super::seeds::medium().surface_cache.high
    }
}
