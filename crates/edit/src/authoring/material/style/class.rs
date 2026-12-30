//! The size class of a part, and what fits on one.

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Class {
    Fine,
    Small,
    Broad,
}

impl Class {
    pub const ALL: [Class; 3] = [Class::Fine, Class::Small, Class::Broad];

    /// `width` in metres.
    pub fn of(width: f32) -> Class {
        match width {
            w if w < 0.15 => Class::Fine,
            w if w < 1.0 => Class::Small,
            _ => Class::Broad,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Class::Fine => "fine",
            Class::Small => "small",
            Class::Broad => "broad",
        }
    }

    /// Metres one repeat covers at least.
    pub fn tile(self) -> f64 {
        match self {
            Class::Fine => 1.0,
            Class::Small => 2.0,
            Class::Broad => 4.0,
        }
    }

    /// The largest stain or chip, in metres.
    pub fn mark(self) -> f64 {
        match self {
            Class::Fine => 0.0,
            Class::Small => 0.025,
            Class::Broad => 0.1,
        }
    }

    /// The share of the style's wear.
    pub fn wear(self) -> f64 {
        match self {
            Class::Fine => 0.0,
            Class::Small => 0.3,
            Class::Broad => 1.0,
        }
    }
}
