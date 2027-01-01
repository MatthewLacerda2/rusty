use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Span, MAX_RESOLUTION_DIVISOR};

/// What a material's `ray_traced_refraction` runs at, for the whole game.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RefractionQuality {
    /// Off, such a surface still marches the screen.
    pub active: bool,
    /// Of the march, whatever its count over the same reach.
    pub steps: u32,
    /// The rays' divisor of the frame's resolution.
    pub trace_resolution_divisor: u32,
    /// Metres.
    pub ray_length: f32,
}

impl RefractionQuality {
    const SPANS: [Span; 3] = [
        Span::count("steps", 256),
        Span::count("trace_resolution_divisor", MAX_RESOLUTION_DIVISOR),
        Span::number("ray_length", 1.0, 500.0),
    ];

    /// Refuses the first number of `written`, an object of these fields, out of its range.
    pub fn check(written: &Value) -> Result<(), String> {
        let number = |s: &Span| written.get(s.name).and_then(Value::as_f64);
        (Self::SPANS.iter())
            .filter_map(|s| Some((s, number(s)?)))
            .try_for_each(|(span, value)| span.check(value))
    }
}
