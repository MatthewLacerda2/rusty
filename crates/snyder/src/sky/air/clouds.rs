use glam::DVec3;

use super::medium::{climb, to_ground, to_shell};
use super::{Air, Dome, SUN_INTENSITY};

/// What a cloud asks of the air. Heights are km over the eye.
impl Air {
    /// How far along `up` a shell is; none with the ground in the way.
    pub(in crate::sky) fn reach(&self, up: f64, height: f64) -> Option<f64> {
        let clear = to_ground(self.eye, up).is_none();
        clear.then(|| to_shell(self.eye, up, self.eye + height))
    }

    /// The light left after so many km along `up`, which does not meet the ground.
    pub(in crate::sky) fn between(&self, up: f64, distance: f64) -> DVec3 {
        let (there, up_there) = climb(self.eye, up, distance, 1.0, up);
        let table = &self.tables.transmittance;
        let beyond = table.toward(there, up_there).max(DVec3::splat(1e-30));
        (table.toward(self.eye, up) / beyond).min(DVec3::ONE)
    }

    /// The light of a sun or moon, `light_up` over level at the eye, at a point so far along `up`
    /// and `cosine` off it: what falls there, and how high the light stands.
    pub(in crate::sky) fn light_at(
        &self,
        (up, distance): (f64, f64),
        (light_up, cosine): (f64, f64),
        strength: f64,
    ) -> (DVec3, f64) {
        let (there, up_there) = climb(self.eye, up, distance, cosine, light_up);
        let light = self.tables.transmittance.light(there, up_there);
        (light * strength * SUN_INTENSITY, up_there)
    }

    /// What its sky gives level ground.
    pub(in crate::sky) fn skylight(&self, light: DVec3, strength: f64) -> DVec3 {
        self.skylight.at(light.y) * strength * SUN_INTENSITY
    }

    /// What it and its sky give level ground.
    pub(in crate::sky) fn daylight(&self, light: DVec3, strength: f64) -> DVec3 {
        self.lit_ground(light, strength)
    }

    pub(in crate::sky) fn dome_under(&self, light: DVec3, strength: f64, height: f64) -> Dome {
        Dome::under(self, light, strength, height)
    }
}
