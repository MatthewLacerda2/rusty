use serde::Deserialize;
use serde_json::{json, Map, Value};

/// The engine's four skies (`Texture.BakeSky`'s `sky`): a preset of the options it covers,
/// over one place and one date, so a game that swaps them by the hour keeps one sun path.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeOfDay {
    Morning,
    Afternoon,
    Evening,
    Night,
}

/// What a `weather` given by hand says for itself, so the sky's own stand aside.
const OF_THE_WEATHER: [&str; 4] = ["clouds", "cloud_type", "cloud_darkness", "haze"];

impl TimeOfDay {
    /// `docs/api/Texture.md`'s table, held to this one by a test.
    fn values(self) -> Value {
        let (time, clouds, cloud_type, cloud_darkness, haze, seed) = match self {
            Self::Morning => ("06:48", 0.25, json!("cirrus"), 0.3, 2.0, 50),
            Self::Afternoon => ("13:20", 0.3, json!("cumulus"), 0.3, 1.0, 2),
            Self::Evening => ("18:00", 0.3, json!("cirrus"), 0.1, 1.5, 154),
            Self::Night => ("23:00", 0.2, json!("cumulus"), 0.8, 1.0, 1),
        };
        json!({
            "latitude": 35, "longitude": 0, "datetime": format!("2026-04-02T{time}:00Z"),
            "clouds": clouds, "cloud_type": cloud_type, "cloud_darkness": cloud_darkness,
            "haze": haze, "seed": seed,
        })
    }

    /// The options a sky is baked from: this one's, under what was `given` by hand.
    pub(super) fn under(self, given: Map<String, Value>) -> Value {
        let mut all = match self.values() {
            Value::Object(preset) => preset,
            _ => Map::new(),
        };
        if given.contains_key("weather") {
            all.retain(|name, _| !OF_THE_WEATHER.contains(&name.as_str()));
        }
        all.extend(given);
        Value::Object(all)
    }
}
