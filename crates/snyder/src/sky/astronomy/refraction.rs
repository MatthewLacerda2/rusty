use glam::DVec3;

/// How much the air lifts what is seen through it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Refraction {
    /// Air density over that of the formula's standard, 1010 mbar and 10 °C.
    density: f64,
}

/// Under this height, in degrees, all of a setting sun or moon is out of sight and the formula
/// soon breaks down.
const SUNK: f64 = -1.0;

impl Refraction {
    /// The standard atmosphere's pressure and temperature, `altitude` metres up.
    pub fn at(altitude: f64) -> Self {
        let pressure = 1013.25 * (1.0 - 2.255_77e-5 * altitude).powf(5.255_88);
        let kelvin = 288.15 - 0.0065 * altitude;
        Self {
            density: pressure / 1010.0 * 283.0 / kelvin,
        }
    }

    pub fn lift(self, direction: DVec3) -> DVec3 {
        let level = direction.x.hypot(direction.z);
        if level < 1e-6 {
            return direction;
        }
        let height = direction.y.atan2(level);
        let lifted = height + (self.minutes(height.to_degrees()) / 60.0).to_radians();
        let flat = lifted.cos() / level;
        DVec3::new(direction.x * flat, lifted.sin(), direction.z * flat)
    }

    /// Arcminutes, for a true height in degrees: Sæmundsson's (Meeus 16.4), and once sunk a tail
    /// that dies away toward the nadir.
    fn minutes(self, height: f64) -> f64 {
        let over = height.max(SUNK);
        let standard = 1.02 / (over + 10.3 / (over + 5.11)).to_radians().tan();
        let tail = SUNK.to_radians().tan() / height.min(SUNK).to_radians().tan();
        self.density * standard.max(0.0) * tail
    }
}

#[cfg(test)]
#[path = "refraction_tests.rs"]
mod tests;
