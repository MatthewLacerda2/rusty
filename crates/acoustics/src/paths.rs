use glam::Vec3;

use crate::Input;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoundPaths {
    pub from: BakedFrom,
    pub zones: Vec<Zone>,
    pub openings: Vec<Opening>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BakedFrom {
    pub settings: Settings,
    /// Metres.
    pub cell: f32,
    /// A hash of the navmesh settings; 0 when no navmesh was read.
    pub floor: u32,
    pub colliders: Vec<Input>,
    pub hand_zones: Vec<Input>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Metres.
    pub min_opening: f32,
    /// Cubic metres; a smaller one joins a neighbour.
    pub min_zone: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            min_opening: 0.5,
            min_zone: 8.0,
        }
    }
}

/// A room, a corridor, a stretch of street.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Zone {
    pub min: Vec3,
    pub max: Vec3,
    /// Cubic metres.
    pub volume: f32,
    /// No walls around it: a street, a roof.
    pub open: bool,
    /// A `SoundZone`.
    pub by_hand: bool,
    pub echo: Echo,
    pub points: Vec<Point>,
    pub links: Vec<Link>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Echo {
    /// Mean metres between hits; a way out counts 0.
    pub length: f32,
    /// Of a hit, `0..1`; a way out takes 1.
    pub absorption: f32,
}

impl Default for Echo {
    fn default() -> Self {
        Self {
            length: 0.0,
            absorption: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub at: Vec3,
    /// In an opening; the zone across holds the same one.
    pub gate: Option<Gate>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gate {
    pub opening: u32,
    pub spot: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Link {
    /// The lower first.
    pub points: [u32; 2],
    pub length: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Opening {
    /// The lower first.
    pub zones: [u32; 2],
    pub width: f32,
    pub faces: Vec<Face>,
    /// One in a doorway, several in a wide mouth.
    pub spots: Vec<Vec3>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub min: Vec3,
    pub max: Vec3,
    /// To the second zone; longer for more faces.
    pub way: Vec3,
}

impl Zone {
    /// `None` when it has no such pair.
    pub fn link(&self, a: u32, b: u32) -> Option<Link> {
        let at = |k: u32| self.points.get(k as usize).map(|p| p.at);
        let length = at(a)?.distance(at(b)?);
        (a < b).then_some(Link {
            points: [a, b],
            length,
        })
    }
}

impl SoundPaths {
    pub fn points(&self) -> usize {
        self.zones.iter().map(|z| z.points.len()).sum()
    }

    pub fn links(&self) -> usize {
        self.zones.iter().map(|z| z.links.len()).sum()
    }
}
