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
    /// Metres; a narrower gap joins nothing.
    pub min_opening: f32,
    /// Cubic metres; a smaller zone joins the neighbour it opens to most.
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

/// A room, a corridor, a stretch of street; `SoundPaths::openings` joins them.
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
    pub points: Vec<Point>,
    pub links: Vec<Link>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Point {
    pub at: Vec3,
    /// Set on a point in an opening; the zone across holds the same one.
    pub gate: Option<Gate>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gate {
    pub opening: u32,
    pub spot: u32,
}

/// Two points of one zone that see each other.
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
    /// One in a doorway, several in a wide mouth.
    pub spots: Vec<Vec3>,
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
