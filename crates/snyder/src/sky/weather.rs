use serde::Deserialize;

use super::clouds::{CloudType, Mix, Name};

/// A preset: what each option it covers is when it is not given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weather {
    Clear,
    #[default]
    Fair,
    Cloudy,
    Overcast,
    Rain,
    Storm,
    Fog,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Values {
    pub clouds: f64,
    pub cloud_type: CloudType,
    pub cloud_darkness: f64,
    pub haze: f64,
}

const fn mix(cumulus: f64, stratus: f64, cirrus: f64) -> CloudType {
    CloudType::Mix(Mix {
        cumulus,
        stratus,
        cirrus,
    })
}

impl Weather {
    /// `docs/api/Texture.md`'s table, held to this one by a test.
    pub fn values(self) -> Values {
        let one = CloudType::One;
        let (clouds, cloud_type, cloud_darkness, haze) = match self {
            Self::Clear => (0.0, one(Name::Cumulus), 0.3, 1.0),
            Self::Fair => (0.3, one(Name::Cumulus), 0.3, 1.0),
            Self::Cloudy => (0.7, mix(0.7, 0.1, 0.2), 0.5, 1.5),
            Self::Overcast => (1.0, one(Name::Stratus), 0.5, 2.0),
            Self::Rain => (1.0, one(Name::Stratus), 0.9, 8.0),
            Self::Storm => (1.0, mix(0.7, 0.3, 0.0), 1.0, 3.0),
            Self::Fog => (1.0, one(Name::Stratus), 0.0, 100.0),
        };
        Values {
            clouds,
            cloud_type,
            cloud_darkness,
            haze,
        }
    }
}
