use glam::Vec3;
use serde::Deserialize;

use crate::image_buf::Size;
use crate::sky::{Moment, Place};

/// `docs/api/Texture.md`'s table: change the two together. An option it does not know is refused
/// by name.
#[derive(Clone, Debug, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    pub latitude: f64,
    pub longitude: f64,
    pub altitude: f64,
    pub datetime: String,
    /// Times a clear day's dust.
    pub haze: f64,
    pub ground: Vec3,
    pub sun_disc: bool,
    pub size: [u32; 2],
    /// A clear sky draws nothing from it.
    pub seed: u64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            latitude: 45.0,
            longitude: 0.0,
            altitude: 0.0,
            datetime: "2026-06-21T12:00:00Z".into(),
            haze: 1.0,
            ground: Vec3::splat(0.3),
            sun_disc: true,
            size: [8192, 4096],
            seed: 0,
        }
    }
}

const MOST_HAZE: f64 = 100.0;

impl Options {
    pub(super) fn when_and_where(&self) -> Result<(Place, Moment), String> {
        let place = Place::new(self.latitude, self.longitude, self.altitude)?;
        Ok((place, Moment::parse(&self.datetime)?))
    }

    pub(super) fn check(&self) -> Result<(), String> {
        if !(0.0..=MOST_HAZE).contains(&self.haze) {
            return Err(format!("haze {} is not between 0 and 100", self.haze));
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
