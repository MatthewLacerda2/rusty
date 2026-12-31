use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::Span;

/// The size of the atlas the point and spot lights share.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(into = "Value", try_from = "Value")]
pub enum LampAtlas {
    Auto,
    /// Texels a side.
    Side(u32),
}

impl LampAtlas {
    const AUTO: &'static str = "auto";
}

impl From<LampAtlas> for Value {
    fn from(atlas: LampAtlas) -> Self {
        match atlas {
            LampAtlas::Auto => LampAtlas::AUTO.into(),
            LampAtlas::Side(side) => side.into(),
        }
    }
}

impl TryFrom<Value> for LampAtlas {
    type Error = String;

    fn try_from(written: Value) -> Result<Self, String> {
        if written == Self::AUTO {
            return Ok(Self::Auto);
        }
        let side = written.as_u64().and_then(|side| u32::try_from(side).ok());
        side.map(Self::Side)
            .ok_or_else(|| format!("lamp_atlas_resolution {written}: want \"auto\" or a number"))
    }
}

/// For the whole game.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ShadowQuality {
    /// The sun's and the lamps'.
    pub active: bool,
    /// Texels a side of each of the sun's cascades.
    pub sun_resolution: u32,
    /// Multiplies the volume's shadow distance.
    pub sun_distance_scale: f32,
    pub lamp_atlas_resolution: LampAtlas,
    /// Metres from the camera past which a point or spot light draws no shadow.
    pub lamp_distance: f32,
}

impl ShadowQuality {
    /// `(name, least, most)`, each a power of two: the atlas packs such tiles, and the cascades
    /// snap by eighths of a map.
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
                let auto = match name {
                    "lamp_atlas_resolution" => "\"auto\" or ",
                    _ => "",
                };
                return Err(format!(
                    "{name} {value} is out of range: want {auto}a power of two from {least} to {most}"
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
