use serde::de::Error;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

/// One, or how much of each.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CloudType {
    One(Name),
    Mix(Mix),
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Name {
    Cumulus,
    Stratus,
    Cirrus,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mix {
    pub cumulus: f64,
    pub stratus: f64,
    pub cirrus: f64,
}

/// By hand, to keep `Name`'s error: `variant_case::decode` reads.
impl<'de> Deserialize<'de> for CloudType {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        let given = Value::deserialize(from)?;
        let read = match given {
            Value::String(_) => Name::deserialize(given).map(Self::One),
            Value::Object(_) => Mix::deserialize(given).map(Self::Mix),
            _ => Err(Error::custom("not a name or a table of them")),
        };
        read.map_err(|e| D::Error::custom(format!("cloud_type: {e}")))
    }
}

impl CloudType {
    /// Lowest first, as `KINDS`; they add up to 1.
    pub fn shares(&self) -> Result<[f64; 3], String> {
        let shares = match self {
            Self::One(Name::Stratus) => [1.0, 0.0, 0.0],
            Self::One(Name::Cumulus) => [0.0, 1.0, 0.0],
            Self::One(Name::Cirrus) => [0.0, 0.0, 1.0],
            Self::Mix(mix) => [mix.stratus, mix.cumulus, mix.cirrus],
        };
        let whole: f64 = shares.iter().sum();
        let good = shares.iter().all(|share| (0.0..=1e6).contains(share)) && whole > 0.0;
        match good {
            true => Ok(shares.map(|share| share / whole)),
            false => Err(format!("cloud_type {shares:?} is not shares over 0")),
        }
    }
}

/// Lengths in km; a pair is for a `cloud_darkness` of 0 and 1.
pub struct Kind {
    /// Over the eye.
    pub base: f32,
    pub thick: [f32; 2],
    /// Per km inside it.
    pub extinction: [f32; 2],
    /// From one cloud to the next, and their length over their width.
    pub cell: f32,
    pub stretch: f32,
    /// How fast it thins upward.
    pub taper: f32,
    /// Its lumps' width and how far they stand out.
    pub lump: f32,
    pub lumpy: f32,
    pub frayed: f32,
    /// How far in from its edge it is full.
    pub soft: f32,
    /// How much its depth varies, which an unbroken deck shows underneath.
    pub patchy: f32,
}

/// Stratus, cumulus, cirrus: the lowest first, none reaching into the next.
pub const KINDS: [Kind; 3] = [
    Kind {
        base: 0.7,
        thick: [0.3, 0.65],
        extinction: [12.0, 45.0],
        cell: 1.3,
        stretch: 1.6,
        taper: 1.6,
        lump: 0.6,
        lumpy: 0.35,
        frayed: 0.25,
        soft: 0.8,
        patchy: 0.8,
    },
    Kind {
        base: 1.4,
        thick: [0.8, 2.2],
        extinction: [14.0, 32.0],
        cell: 1.4,
        stretch: 1.0,
        taper: 1.7,
        lump: 0.8,
        lumpy: 0.8,
        frayed: 0.6,
        soft: 0.2,
        patchy: 0.4,
    },
    Kind {
        base: 8.0,
        thick: [0.4, 0.9],
        extinction: [0.8, 3.0],
        cell: 2.6,
        stretch: 5.0,
        taper: 0.8,
        lump: 1.4,
        lumpy: 0.8,
        frayed: 0.5,
        soft: 1.4,
        patchy: 0.5,
    },
];
