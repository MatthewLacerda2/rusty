use glam::DVec3;

pub(super) const GROUND_KM: f64 = 6360.0;
pub(super) const TOP_KM: f64 = 6460.0;

// The paper's Earth, for red, green and blue: scattering and absorption per km at sea level.
const RAYLEIGH: DVec3 = DVec3::new(5.802e-3, 13.558e-3, 33.1e-3);
const MIE: f64 = 3.996e-3;
const MIE_ABSORBED: f64 = 0.444e-3;
const OZONE: DVec3 = DVec3::new(0.650e-3, 1.881e-3, 0.085e-3);

pub(super) struct Medium {
    pub haze: f64,
    pub ground: DVec3,
}

/// The air at one height, per km.
pub(super) struct Sample {
    pub rayleigh: DVec3,
    pub mie: f64,
    pub extinction: DVec3,
}

impl Sample {
    pub fn scattering(&self) -> DVec3 {
        self.rayleigh + self.mie
    }
}

impl Medium {
    pub fn at(&self, radius: f64) -> Sample {
        let height = (radius - GROUND_KM).max(0.0);
        let rayleigh = RAYLEIGH * (-height / 8.0).exp();
        let dust = self.haze * (-height / 1.2).exp();
        let ozone = OZONE * (1.0 - (height - 25.0).abs() / 15.0).max(0.0);
        Sample {
            rayleigh,
            mie: MIE * dust,
            extinction: rayleigh + (MIE + MIE_ABSORBED) * dust + ozone,
        }
    }
}

/// The horizon's depth under level, in radians.
pub(super) fn dip(radius: f64) -> f64 {
    (GROUND_KM / radius).min(1.0).acos()
}

/// `up` is the cosine of the ray's zenith angle.
pub(super) fn to_top(radius: f64, up: f64) -> f64 {
    to_shell(radius, up, TOP_KM)
}

pub(super) fn to_shell(radius: f64, up: f64, shell: f64) -> f64 {
    let across = radius * radius * (1.0 - up * up);
    ((shell * shell - across).max(0.0).sqrt() - radius * up).max(0.0)
}

pub(super) fn to_ground(radius: f64, up: f64) -> Option<f64> {
    let across = radius * radius * (1.0 - up * up);
    let depth = GROUND_KM * GROUND_KM - across;
    (up < 0.0 && depth >= 0.0).then(|| (-radius * up - depth.sqrt()).max(0.0))
}

/// The radius `along` a ray, and the cosine of the zenith angle there of a direction that makes
/// `cosine` with the ray and `other_up` with the zenith at its start.
pub(super) fn climb(radius: f64, up: f64, along: f64, cosine: f64, other_up: f64) -> (f64, f64) {
    let there = (radius * radius + along * along + 2.0 * radius * up * along).sqrt();
    (
        there,
        ((radius * other_up + along * cosine) / there).clamp(-1.0, 1.0),
    )
}

/// The middles and widths of `count` steps over `length`, short near the eye where the air
/// is thick.
pub(super) fn steps(length: f64, count: usize) -> impl Iterator<Item = (f64, f64)> {
    let edge = move |i: usize| length * (i as f64 / count as f64).powi(2);
    (0..count).map(move |i| ((edge(i) + edge(i + 1)) / 2.0, edge(i + 1) - edge(i)))
}

/// Light scattered evenly over a step and dimmed on its way through it.
pub(super) fn gathered(source: DVec3, extinction: DVec3, step: f64) -> DVec3 {
    source * (DVec3::ONE - (-extinction * step).exp()) / extinction
}
