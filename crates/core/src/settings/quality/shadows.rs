use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Span;

/// How good shadows are and how far they reach, for the whole game.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShadowQuality {
    /// The sun's and the lamps'.
    pub active: bool,
    /// Texels a side of each of the sun's cascades.
    pub sun_resolution: u32,
    /// Multiplies the volume's shadow distance.
    pub sun_distance_scale: f32,
    /// Texels a side of the atlas the point and spot lights share.
    pub lamp_atlas_resolution: u32,
    /// Metres from the camera past which a point or spot light draws no shadow.
    pub lamp_distance: f32,
}

impl ShadowQuality {
    /// `(name, least, most)`, each a power of two: the atlas packs square power-of-two tiles, and
    /// the cascades snap by eighths of a map.
    const SIDES: [(&'static str, u32, u32); 2] = [
        ("sun_resolution", 256, 4096),
        ("lamp_atlas_resolution", 512, 8192),
    ];
    const NUMBERS: [Span; 2] = [
        Span::number("sun_distance_scale", 0.125, 4.0),
        Span::number("lamp_distance", 1.0, 10_000.0),
    ];

    /// Refuses the first number of `written`, an object of these fields, that cannot be drawn.
    pub fn check(written: &Value) -> Result<(), String> {
        let number = |name: &str| written.get(name).and_then(Value::as_f64);
        for (name, least, most) in Self::SIDES {
            let Some(value) = number(name) else { continue };
            let whole = (least..=most).contains(&(value as u32)) && value.fract() == 0.0;
            if !(whole && (value as u32).is_power_of_two()) {
                return Err(format!(
                    "{name} {value} is out of range: want a power of two from {least} to {most}"
                ));
            }
        }
        (Self::NUMBERS.iter())
            .filter_map(|s| Some((s, number(s.name)?)))
            .try_for_each(|(span, value)| span.check(value))
    }
}

impl Default for ShadowQuality {
    fn default() -> Self {
        super::seeds::medium().shadows
    }
}
