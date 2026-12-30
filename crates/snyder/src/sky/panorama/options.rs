use glam::Vec3;
use serde::de::Error;
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};

use crate::image_buf::Size;
use crate::sky::weather::Values;
use crate::sky::{night, CloudType, Moment, Place, TimeOfDay, Weather};

/// `docs/api/Texture.md`'s table: change the two together. An option it does not know is refused
/// by name. `sky` ([`TimeOfDay`]) is read too, under the rest.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields, remote = "Self")]
pub struct Options {
    pub latitude: f64,
    pub longitude: f64,
    pub altitude: f64,
    pub datetime: String,
    /// What the four after it are when they are not given.
    pub weather: Weather,
    /// The share of the sky they cover.
    pub clouds: Option<f64>,
    pub cloud_type: Option<CloudType>,
    pub cloud_darkness: Option<f64>,
    /// Times a clear day's dust.
    pub haze: Option<f64>,
    pub ground: Vec3,
    pub sun_disc: bool,
    pub moon_disc: bool,
    /// How many, the brightest first; 0 draws no planet and no Milky Way either.
    pub stars: u32,
    pub light_pollution: f64,
    /// The whole bake's; none follows the light there is (`Night::gain`).
    pub gain: Option<f64>,
    pub size: [u32; 2],
    /// The clouds, the stars, and the clouds of the Milky Way.
    pub seed: u64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            latitude: 45.0,
            longitude: 0.0,
            altitude: 0.0,
            datetime: "2026-06-21T12:00:00Z".into(),
            weather: Weather::default(),
            clouds: None,
            cloud_type: None,
            cloud_darkness: None,
            haze: None,
            ground: Vec3::splat(0.3),
            sun_disc: true,
            moon_disc: true,
            stars: night::NAKED_EYE,
            light_pollution: 0.0,
            gain: None,
            size: [8192, 4096],
            seed: 0,
        }
    }
}

impl<'de> Deserialize<'de> for Options {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let mut given = Map::deserialize(from)?;
        let all = match given.remove("sky") {
            Some(sky) => TimeOfDay::deserialize(sky)
                .map_err(D::Error::custom)?
                .under(given),
            None => Value::Object(given),
        };
        Options::deserialize(all).map_err(D::Error::custom)
    }
}

const MOST_HAZE: f64 = 100.0;
const MOST_STARS: u32 = 100_000;
const MOST_GAIN: f64 = 1e8;

impl Options {
    pub(super) fn when_and_where(&self) -> Result<(Place, Moment), String> {
        let place = Place::new(self.latitude, self.longitude, self.altitude)?;
        Ok((place, Moment::parse(&self.datetime)?))
    }

    /// The weather's, but for what was given by hand.
    pub(super) fn settled(&self) -> Values {
        let preset = self.weather.values();
        Values {
            clouds: self.clouds.unwrap_or(preset.clouds),
            cloud_type: self.cloud_type.unwrap_or(preset.cloud_type),
            cloud_darkness: self.cloud_darkness.unwrap_or(preset.cloud_darkness),
            haze: self.haze.unwrap_or(preset.haze),
        }
    }

    pub(super) fn check(&self) -> Result<(), String> {
        let settled = self.settled();
        if !(0.0..=MOST_HAZE).contains(&settled.haze) {
            return Err(format!("haze {} is not between 0 and 100", settled.haze));
        }
        for (name, share) in [
            ("clouds", settled.clouds),
            ("cloud_darkness", settled.cloud_darkness),
            ("light_pollution", self.light_pollution),
        ] {
            if !(0.0..=1.0).contains(&share) {
                return Err(format!("{name} {share} is not between 0 and 1"));
            }
        }
        settled.cloud_type.shares()?;
        if self.stars > MOST_STARS {
            return Err(format!("stars {} is more than {MOST_STARS}", self.stars));
        }
        if let Some(gain) = self.gain.filter(|g| !(*g > 0.0 && *g <= MOST_GAIN)) {
            return Err(format!("gain {gain} is not over 0 and up to {MOST_GAIN}"));
        }
        if self
            .ground
            .to_array()
            .iter()
            .any(|c| !(0.0..=1.0).contains(c))
        {
            let [r, g, b] = self.ground.to_array();
            return Err(format!(
                "ground {{{r}, {g}, {b}}} has a channel not between 0 and 1"
            ));
        }
        Ok(())
    }

    pub(super) fn extent(&self) -> Result<Size, String> {
        let [width, height] = self.size;
        if height == 0 || u64::from(width) != 2 * u64::from(height) {
            return Err(format!("size {width}x{height} is not 2:1"));
        }
        Ok(Size::new(width, height))
    }
}
